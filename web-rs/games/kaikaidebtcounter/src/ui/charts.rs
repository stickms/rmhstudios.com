//! The charts of the panel that are SVG: the accrual line, the two views of the kinds, the histogram, the week and the
//! two lists of people (`stats/`).

use kit::{Html, T, act, html, number, use_t};

use super::parts::{self, avatar, money_row, readout, row, series, swatch};
use super::{App, Msg, words};
use crate::engine::debt::{category_index, format_compact, format_debt, format_month, format_share, n, padded};
use crate::engine::stats::{
    self, PersonStat, Stats, Tile, closed, line_path, linear, log_scale, log_ticks, nice_ticks, value_now,
};

fn frame(pointer: &str, size: (u32, u32), class: &str, title: &str, desc: &str, body: Html) -> Html {
    html! {
        svg viewBox={ "0 0 " (size.0) " " (size.1) } class={ "kd-chart " (class) } role="img" data-pointer=(pointer) {
            title { (title) }
            desc { (desc) }
            (body)
        }
    }
}

fn grid_lines(left: f64, right: f64, bottom: f64, ys: &[f64]) -> Html {
    html! {
        g aria-hidden="true" {
            @for y in ys { line class="kd-chart__grid" x1=(n(left)) x2=(n(right)) y1=(n(*y)) y2=(n(*y)) {} }
            line class="kd-chart__axis" x1=(n(left)) x2=(n(right)) y1=(n(bottom)) y2=(n(bottom)) {}
        }
    }
}

fn label(x: f64, y: f64, anchor: &str, middle: bool, text: &str) -> Html {
    html! {
        text class="kd-chart__label" x=(n(x)) y=(n(y)) text-anchor=(anchor) dominant-baseline=[middle.then_some("middle")] { (text) }
    }
}

fn hovered(app: &App, chart: &str) -> Option<usize> {
    app.hover.as_ref().filter(|(of, _)| of == chart).map(|(_, at)| *at)
}

struct Point {
    at: f64,
    cents: f64,
    principal: f64,
    count: f64,
    projected: bool,
}

struct Accrual {
    points: Vec<Point>,
    split: usize,
    from: f64,
    to: f64,
    max: f64,
    min: f64,
}

fn accrual_model(app: &App, books: &Stats, basis: f64) -> Accrual {
    let (mut principal, mut total) = (0.0, 0.0);
    let mut points: Vec<Point> = books
        .timeline
        .iter()
        .map(|month| {
            principal += month.principal_cents;
            total += month.basis_cents;
            let cents = value_now(total, stats::end_of_month(month.start_ms));
            Point { at: month.start_ms, cents, principal, count: month.count, projected: false }
        })
        .collect();
    let split = points.len();
    let days = [30.0, 365.0, 3_652.0][app.horizon];
    let to = app.now + days * 86_400_000.0;
    for i in 0..=60 {
        let at = app.now + (to - app.now) * f64::from(i) / 60.0;
        points.push(Point { at, cents: value_now(basis, at), principal, count: 0.0, projected: true });
    }
    let from = points.first().map_or(app.now, |p| p.at);
    let max = points.iter().fold(1.0_f64, |m, p| m.max(p.cents));
    let min = points.iter().filter(|p| p.cents > 0.0).fold(f64::INFINITY, |m, p| m.min(p.cents));
    Accrual { points, split, from, to, max, min: if min.is_finite() { min } else { 1.0 } }
}

/// The basis the accrual line is drawn forward from: the filter's, or the whole.
pub fn scoped_basis(app: &App, books: &Stats) -> f64 {
    if app.filter.iter().any(|on| *on) {
        books.categories.iter().filter(|c| app.filter[category_index(&c.category)]).map(|c| c.basis_cents).sum()
    } else {
        books.totals.basis_cents
    }
}

/// A ranked row: the kind, what it is ranked by, and where it stands in the answer.
pub fn ranked(books: &Stats, by_count: bool, now: f64) -> Vec<(usize, f64, usize)> {
    let mut rows: Vec<(usize, f64, usize)> = books
        .categories
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let value = if by_count { c.count } else { value_now(c.basis_cents, now) };
            (category_index(&c.category), value, i)
        })
        .collect();
    kit::js::sort_by(&mut rows, |a, b| b.1.total_cmp(&a.1));
    rows
}

/// The treemap's tiles, and the values they are cut by.
pub fn tiles(books: &Stats, now: f64) -> (Vec<Tile>, Vec<f64>) {
    let values: Vec<f64> = books.categories.iter().map(|c| value_now(c.basis_cents, now)).collect();
    (stats::squarify(&values, 720.0, 360.0), values)
}

/// What is under the pointer, `fx` and `fy` from 0 to 1 across the chart.
pub fn hit(app: &App, books: &Stats, chart: &str, fx: f64, fy: f64) -> Option<usize> {
    let within = |i: f64, count: usize| (i >= 0.0 && i < count as f64).then_some(i as usize);
    match chart {
        "accrual" => {
            let model = accrual_model(app, books, scoped_basis(app, books));
            let x = linear(model.from, model.to, 58.0, 706.0);
            let xs: Vec<f64> = model.points.iter().map(|p| x(p.at)).collect();
            stats::nearest(&xs, fx * 720.0)
        }
        "bars" => within(((fy * 300.0 - 8.0) / (266.0 / 8.0)).floor(), books.categories.len()),
        "tree" => {
            let (x, y) = (fx * 720.0, fy * 360.0);
            tiles(books, app.now).0.iter().position(|t| x >= t.x && x <= t.x + t.w && y >= t.y && y <= t.y + t.h)
        }
        "hist" => {
            let band = 656.0 / books.distribution.len().max(1) as f64;
            within(((fx * 720.0 - 52.0) / band).floor(), books.distribution.len())
        }
        "rhythm" => {
            let column = within(((fx * 720.0 - 40.0) / (672.0 / 24.0)).floor(), 24)?;
            let row = within(((fy * 260.0 - 22.0) / (230.0 / 7.0)).floor(), 7)?;
            Some(row * 24 + column)
        }
        _ => None,
    }
}

fn accrual_chart(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let title = t.s("stats.accrual.title", "What he has owed, and what he will");
    let model = accrual_model(app, books, scoped_basis(app, books));
    let x = linear(model.from, model.to, 58.0, 706.0);
    let (linear_y, log_y) = (linear(0.0, model.max, 270.0, 14.0), log_scale(model.min, model.max, 270.0, 14.0));
    let y = |cents: f64| if app.log_scale { log_y(cents) } else { linear_y(cents) };
    let ticks = if app.log_scale { log_ticks(model.min, model.max) } else { nice_ticks(0.0, model.max, 5.0) };
    let drawn: Vec<(f64, f64)> = model.points.iter().map(|p| (x(p.at), y(p.cents))).collect();
    let past = &drawn[..(model.split + 1).min(drawn.len())];
    let future = &drawn[model.split.saturating_sub(1).min(drawn.len())..];
    let past_line = line_path(past);
    let area = match (past.first(), past.last()) {
        (Some(first), Some(last)) => closed(&past_line, last.0, first.0, 270.0),
        _ => String::new(),
    };
    let active = hovered(app, "accrual").and_then(|i| model.points.get(i));
    let controls =
        parts::toggle(app.log_scale, None, &Msg::LogScale, html! { (t.s("stats.control.log", "Log scale")) });
    let footer = parts::tabs(
        "kd-horizon",
        t.s("stats.horizon.label", "How far ahead to project"),
        true,
        "",
        app.horizon,
        &[
            ("month", t.s("stats.horizon.month", "Next 30 days")),
            ("year", t.s("stats.horizon.year", "Next year")),
            ("decade", t.s("stats.horizon.decade", "Next decade")),
        ],
        Msg::Horizon,
    );
    let body = if model.split == 0 {
        html! { p class="py-10 text-center text-sm text-site-text-muted" { (t.s("stats.empty", "Nothing on the books yet — add a line and it appears here.")) } }
    } else {
        let now_x = x(app.now);
        html! {
            (frame("accrual", (720, 300), "", title,
                t.s("stats.accrual.desc", "A line chart of the total debt over time, compounding continuously, with a dashed forward projection from the current balance."),
                html! {
                    (grid_lines(58.0, 706.0, 270.0, &ticks.iter().map(|v| y(*v)).collect::<Vec<_>>()))
                    g aria-hidden="true" {
                        @for tick in &ticks { (label(50.0, y(*tick), "end", true, &format_compact(*tick))) }
                    }
                    g aria-hidden="true" {
                        (label(76.0, 286.0, "middle", true, &format_month(model.from)))
                        (label(now_x, 286.0, "middle", true, t.s("stats.now", "now")))
                        (label(684.0, 286.0, "middle", true, &format_month(model.to)))
                    }
                    line class="kd-chart__crosshair" x1=(n(now_x)) x2=(n(now_x)) y1="14" y2="270" aria-hidden="true" {}
                    g class="kd-series-0" {
                        path class="kd-chart__area" d=(area) {}
                        path class="kd-chart__line" d=(past_line) {}
                        path class="kd-chart__line kd-chart__line--projected" d=(line_path(future)) {}
                        @if let Some(at) = active {
                            line class="kd-chart__crosshair" x1=(n(x(at.at))) x2=(n(x(at.at))) y1="14" y2="270" {}
                            circle class="kd-chart__marker" cx=(n(x(at.at))) cy=(n(y(at.cents))) r="5" {}
                        }
                    }
                }))
            @if let Some(at) = active {
                (readout(x(at.at) / 720.0, y(at.cents) / 300.0, html! {
                    p class="mb-1 font-medium text-site-text" { (format_month(at.at)) }
                    (money_row(if at.projected { t.s("stats.accrual.projected", "Projected balance") } else { t.s("stats.accrual.balance", "Balance") }, at.cents))
                    @if !at.projected {
                        (money_row(t.s("stats.accrual.principal", "Face value logged"), at.principal))
                        (row(None, t.s("stats.accrual.added", "Lines that month"), &(at.count as i64).to_string()))
                    }
                }))
            }
        }
    };
    parts::card(title, Some(t.s("stats.accrual.hint", "Solid is history — everything logged by that month, compounded to that month. Dashed is the same curve run forward from today’s books, assuming nobody adds another thing.")),
        Some(controls), body, Some(footer))
}

fn people(t: T, list: &[PersonStat], now: f64, colour: usize, title: &str, hint: &str, empty: &str) -> Html {
    let max = list.iter().fold(1.0_f64, |m, p| m.max(value_now(p.basis_cents, now)));
    html! {
        section data-key=(title) class="rule-section flex flex-col gap-3" {
            div class="flex flex-col gap-0.5" {
                h3 class="font-display text-sm font-semibold text-site-text" { (title) }
                p class="text-xs text-pretty text-site-text-muted" { (hint) }
            }
            @if list.is_empty() {
                p class="py-6 text-center text-sm text-site-text-muted" { (empty) }
            } @else {
                ol class="flex flex-col gap-1.5" {
                    @for (i, one) in list.iter().enumerate() {
                        @let handle = one.person.handle.as_deref().filter(|h| !h.is_empty());
                        @let name = one.person.name.clone().unwrap_or_else(|| handle.map_or_else(|| "Someone".into(), |h| ["@", h].concat()));
                        @let value = value_now(one.basis_cents, now);
                        @let count = one.count as i64;
                        li data-key=(one.person.id) class="flex flex-col gap-1" {
                            div class="flex items-center gap-2 text-xs" {
                                span class="w-4 shrink-0 text-site-text-muted tabular-nums" { (i + 1) }
                                (avatar(one.person.image.as_deref(), 20, "shrink-0"))
                                @if let Some(handle) = handle {
                                    a href={ "/u/" (handle) } class="min-w-0 truncate text-site-text underline-offset-4 hover:underline" { (name) }
                                } @else {
                                    span class="min-w-0 truncate text-site-text" { (name) }
                                }
                                span class="ml-auto shrink-0 font-medium text-site-text tabular-nums" { (format_debt(value)) }
                                span class="w-14 shrink-0 text-right text-site-text-muted tabular-nums" {
                                    (t.with("stats.readout.linesShort", if count == 1 { "{{count}} line" } else { "{{count}} lines" }, &[("count", &count)]))
                                }
                            }
                            div class="h-1.5 w-full overflow-hidden rounded-full bg-site-surface-active" aria-hidden="true" {
                                div class={ "h-full rounded-full bg-current " (series(colour)) } style={ "width:" (n((value / max * 100.0).max(2.0))) "%" } {}
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn overview(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    html! {
        (accrual_chart(app, books))
        div class="grid grid-cols-1 gap-3 sm:gap-4 lg:grid-cols-2" {
            (people(t, &books.creditors, app.now, 2, t.s("stats.creditors.title", "Who he owes the most"),
                t.s("stats.creditors.hint", "Includes debts he ran up before anyone was counting — a recovered receipt names a real member as its creditor whether or not they ever logged anything."),
                t.s("stats.creditors.empty", "Nobody yet.")))
            (people(t, &books.contributors, app.now, 5, t.s("stats.contributors.title", "Who put it there"),
                t.s("stats.contributors.hint", "Members who have added a line themselves, ranked by what those lines are worth now."),
                t.s("stats.contributors.empty", "Nobody has added anything yet.")))
        }
    }
}

fn lines(t: T, count: f64) -> Html {
    row(None, t.s("stats.readout.lines", "Lines"), &number(count))
}

fn bars(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let title = t.s("stats.categories.title", "What he owes it on");
    let rows = ranked(books, app.by_count, app.now);
    let total: f64 = rows.iter().map(|r| r.1).sum();
    let height = 266.0 / rows.len().max(1) as f64;
    let thick = (height - 6.0).min(26.0);
    let x = linear(0.0, rows.first().map_or(1.0, |r| r.1).max(1.0), 96.0, 660.0);
    let filtering = app.filter.iter().any(|on| *on);
    let hover = hovered(app, "bars");
    let controls = parts::toggle(
        app.by_count,
        None,
        &Msg::ByCount,
        html! {
            (if app.by_count { t.s("stats.control.byCount", "By line count") } else { t.s("stats.control.byValue", "By value") })
        },
    );
    let body = html! {
        (frame("bars", (720, 300), "", title, t.s("stats.categories.desc", "A ranked bar chart of the debt by category."), html! {
            (grid_lines(96.0, 660.0, 274.0, &[]))
            @for (i, (category, value, _)) in rows.iter().enumerate() {
                @let cy = 8.0 + i as f64 * height + height / 2.0;
                @let width = (x(*value) - 96.0).max(2.0);
                g data-key={ "bar-" (category) } class=(series(*category)) opacity=(if filtering && !app.filter[*category] { "0.28" } else { "1" }) {
                    (label(86.0, cy, "end", true, words::category(t, *category)))
                    rect class="kd-chart__bar" x="96" y=(n(cy - thick / 2.0)) width=(n(width)) height=(n(thick)) opacity=(if hover == Some(i) { "1" } else { "0.86" }) {}
                    (label(104.0 + width, cy, "start", true, &if app.by_count { number(*value) } else { format_compact(*value) }))
                }
            }
            line class="kd-chart__axis" x1="96" x2="96" y1="8" y2="274" {}
        }))
        @if let Some((category, value, at)) = hover.and_then(|i| rows.get(i)) {
            @let stat = &books.categories[*at];
            (readout(0.5, 0.12, html! {
                p class="mb-1 flex items-center gap-1.5 font-medium text-site-text" { (swatch(*category)) (words::category(t, *category)) }
                (money_row(t.s("stats.readout.worthNow", "Worth now"), value_now(stat.basis_cents, app.now)))
                (money_row(t.s("stats.readout.faceValue", "Face value"), stat.principal_cents))
                (lines(t, stat.count))
                (row(None, t.s("stats.readout.share", "Share"), &format_share(value / total.max(1.0))))
                (money_row(t.s("stats.readout.biggest", "Biggest single line"), stat.max_cents))
            }))
        }
    };
    parts::card(title, Some(t.s("stats.categories.hint", "Every category, ranked. Click a bar to filter the whole panel to it — the numbers, the other charts and the three spatial views all follow.")), Some(controls), body, None)
}

fn treemap(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let title = t.s("stats.treemap.title", "The pile, to scale");
    let (tiles, values) = tiles(books, app.now);
    let total: f64 = values.iter().sum();
    let filtering = app.filter.iter().any(|on| *on);
    let hover = hovered(app, "tree");
    let body = html! {
        (frame("tree", (720, 360), "rounded-site-sm", title, t.s("stats.treemap.desc", "A treemap where each category’s area is its share of the total debt."), html! {
            @for (i, tile) in tiles.iter().enumerate() {
                @let category = category_index(&books.categories[tile.index].category);
                g data-key={ "tile-" (category) } class=(series(tile.index)) opacity=(if filtering && !app.filter[category] { "0.3" } else { "1" }) {
                    rect x=(n(tile.x + 1.0)) y=(n(tile.y + 1.0)) width=(n((tile.w - 2.0).max(0.0))) height=(n((tile.h - 2.0).max(0.0))) fill="currentColor" rx="4" opacity=(if hover == Some(i) { "1" } else { "0.9" }) {}
                    @if tile.w > 76.0 && tile.h > 34.0 {
                        text x=(n(tile.x + 10.0)) y=(n(tile.y + 20.0)) class="kd-tile__label" text-anchor="start" { (words::category(t, category)) }
                        text x=(n(tile.x + 10.0)) y=(n(tile.y + 35.0)) class="kd-tile__label" text-anchor="start" { (format_share(values[tile.index] / total.max(1.0))) }
                    }
                }
            }
        }))
        @if let Some(tile) = hover.and_then(|i| tiles.get(i)) {
            @let stat = &books.categories[tile.index];
            (readout((tile.x + tile.w / 2.0) / 720.0, (tile.y + tile.h / 2.0) / 360.0, html! {
                p class="mb-1 flex items-center gap-1.5 font-medium text-site-text" { (swatch(tile.index)) (words::category(t, category_index(&stat.category))) }
                (money_row(t.s("stats.readout.worthNow", "Worth now"), value_now(stat.basis_cents, app.now)))
                (row(None, t.s("stats.readout.share", "Share"), &format_share(values[tile.index] / total.max(1.0))))
                (lines(t, stat.count))
            }))
        }
    };
    parts::card(title, Some(t.s("stats.treemap.hint", "Area is share of the compounded balance. Every tile is the same eight colours as everywhere else on this page; click one to filter.")), None, body, None)
}

fn histogram(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let title = t.s("stats.distribution.title", "How big a debt usually is");
    let list = &books.distribution;
    let max = list.iter().fold(1.0_f64, |m, b| m.max(b.count));
    let total: f64 = list.iter().map(|b| b.count).sum();
    let band = 656.0 / list.len().max(1) as f64;
    let (linear_y, log_y) = (linear(0.0, max, 216.0, 12.0), log_scale(1.0, max, 216.0, 12.0));
    let y = |count: f64| if app.log_counts { log_y(count) } else { linear_y(count) };
    let marks: Vec<f64> = if app.log_counts {
        vec![1.0, 10.0, 100.0, 1_000.0, 10_000.0]
    } else {
        vec![max * 0.25, max * 0.5, max * 0.75, max]
    };
    let hover = hovered(app, "hist");
    let controls =
        parts::toggle(app.log_counts, None, &Msg::LogCounts, html! { (t.s("stats.control.logCount", "Log counts")) });
    let body = html! {
        (frame("hist", (720, 260), "", title, t.s("stats.distribution.desc", "A histogram of individual debt amounts in log-spaced buckets."), html! {
            (grid_lines(52.0, 708.0, 216.0, &marks.iter().filter(|v| **v <= max).map(|v| y(*v)).collect::<Vec<_>>()))
            g class="kd-series-1" {
                @for (i, bucket) in list.iter().enumerate() {
                    @let tall = (216.0 - y(bucket.count.max(if app.log_counts { 1.0 } else { 0.0 }))).max(0.0);
                    rect class="kd-chart__bar" x=(n(54.0 + i as f64 * band)) y=(n(216.0 - tall)) width=(n((band - 4.0).max(2.0)))
                        height=(n(if bucket.count == 0.0 { 0.0 } else { tall.max(2.0) })) opacity=(if hover == Some(i) { "1" } else { "0.85" }) {}
                }
            }
            g aria-hidden="true" {
                @for bucket in list.iter().filter(|b| b.index % 2 == 0) {
                    (label(52.0 + bucket.index as f64 * band + band / 2.0, if bucket.index % 4 == 0 { 230.0 } else { 243.0 }, "middle", true, &format_compact(bucket.lo_cents)))
                }
            }
        }))
        @if let Some((i, bucket)) = hover.and_then(|i| Some((i, list.get(i)?))) {
            (readout((52.0 + i as f64 * band + band / 2.0) / 720.0, 0.2, html! {
                p class="mb-1 font-medium text-site-text" { (stats::distribution_label(bucket.index)) }
                (lines(t, bucket.count))
                (row(None, t.s("stats.readout.share", "Share"), &format_share(bucket.count / total.max(1.0))))
                (money_row(t.s("stats.readout.faceValue", "Face value"), bucket.principal_cents))
            }))
        }
    };
    parts::card(title, Some(t.s("stats.distribution.hint", "Buckets are log-spaced, because the amounts are: the median line is a few dollars and the tail runs to whatever the appraiser felt like that day.")), Some(controls), body, None)
}

pub fn composition(app: &App, books: &Stats) -> Html {
    html! { (bars(app, books)) (treemap(app, books)) (histogram(app, books)) }
}

pub fn week(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let title = t.s("stats.rhythm.title", "When it happens");
    let cells = stats::rhythm(&books.rhythm);
    let mut occupied: Vec<f64> = cells.iter().map(|c| c.count).filter(|c| *c > 0.0).collect();
    kit::js::sort_by(&mut occupied, f64::total_cmp);
    let breaks: Vec<f64> = (1..5).map(|i| occupied.get(occupied.len() * i / 5).copied().unwrap_or(0.0)).collect();
    let step = |count: f64| if count <= 0.0 { 0 } else { (1 + breaks.iter().filter(|b| count > **b).count()).min(5) };
    let busiest = cells.iter().fold(None, |best: Option<&stats::Rhythm>, cell| match best {
        Some(best) if cell.count <= best.count => Some(best),
        _ => Some(cell),
    });
    let (width, height) = (672.0 / 24.0, 230.0 / 7.0);
    let hover = hovered(app, "rhythm");
    let hour = |h: u32| padded(u64::from(h), 2);
    let footer = html! {
        div class="flex flex-wrap items-center gap-3 text-xs text-site-text-muted" {
            span class="flex items-center gap-1.5" {
                (t.s("stats.rhythm.less", "Fewer"))
                @for i in 0..6 { span aria-hidden="true" class={ "inline-block size-3 rounded-[3px] bg-current kd-heat-" (i) } {} }
                (t.s("stats.rhythm.more", "More"))
            }
            @if let Some(busy) = busiest.filter(|c| c.count > 0.0) {
                @let count = busy.count as i64;
                span {
                    (t.with("stats.rhythm.peak", if count == 1 { "Busiest: {{day}} at {{hour}}:00 UTC ({{count}} line)" } else { "Busiest: {{day}} at {{hour}}:00 UTC ({{count}} lines)" },
                        &[("day", &words::weekday(t, busy.weekday)), ("hour", &hour(busy.hour)), ("count", &count)]))
                }
            }
        }
    };
    let body = html! {
        (frame("rhythm", (720, 260), "", title, t.s("stats.rhythm.desc", "A heatmap of debt lines by day of the week and hour of the day, in UTC."), html! {
            g aria-hidden="true" {
                @for h in [0_u32, 4, 8, 12, 16, 20] { (label(40.0 + f64::from(h) * width + width / 2.0, 14.0, "middle", false, &hour(h))) }
            }
            @for (i, cell) in cells.iter().enumerate() {
                g class={ "kd-heat-" (step(cell.count)) } {
                    rect class=(if hover.is_some_and(|at| at != i) { "kd-heat__cell kd-heat__cell--dim" } else { "kd-heat__cell" })
                        x=(n(41.0 + f64::from(cell.hour) * width)) y=(n(23.0 + f64::from(cell.weekday) * height))
                        width=(n((width - 2.0).max(1.0))) height=(n((height - 2.0).max(1.0))) {}
                }
            }
            g aria-hidden="true" {
                @for d in 0..7_u32 { (label(32.0, 22.0 + f64::from(d) * height + height / 2.0, "end", true, words::weekday(t, d))) }
            }
        }))
        @if let Some(cell) = hover.and_then(|i| cells.get(i)) {
            (readout((40.0 + f64::from(cell.hour) * width + width / 2.0) / 720.0, (22.0 + f64::from(cell.weekday) * height + height / 2.0) / 260.0, html! {
                p class="mb-1 font-medium text-site-text" {
                    (t.with("stats.rhythm.cell", "{{day}}, {{hour}}:00 UTC", &[("day", &words::weekday(t, cell.weekday)), ("hour", &hour(cell.hour))]))
                }
                (lines(t, cell.count))
                (money_row(t.s("stats.readout.worthNow", "Worth now"), value_now(cell.basis_cents, app.now)))
            }))
        }
    };
    parts::card(title, Some(t.s("stats.rhythm.hint", "Every line on the books by UTC weekday and hour. Darker means busier; an untinted cell means nothing has ever been logged in that hour.")), None, body, Some(footer))
}

/// The pressed state of a legend entry, and what a press does.
pub fn legend(app: &App, books: &Stats, name: &str) -> Html {
    let t = use_t("c-kaikai-debt");
    let filtering = app.filter.iter().any(|on| *on);
    html! {
        ul class="flex flex-wrap gap-x-3 gap-y-1.5" aria-label=(name) {
            @for stat in &books.categories {
                @let i = category_index(&stat.category);
                li data-key=(stat.category) class="min-w-0" {
                    button type="button" data-do=(act(&Msg::Category(i))) aria-pressed=(if filtering && app.filter[i] { "true" } else { "false" })
                        class={ "flex min-w-0 items-center gap-1.5 rounded-site-sm px-1.5 py-1 text-xs transition-colors hover:bg-site-surface-active focus-visible:bg-site-surface-active "
                            (if !filtering || app.filter[i] { "text-site-text" } else { "text-site-text-muted opacity-45" }) } {
                        (swatch(i))
                        span class="truncate" { (words::category(t, i)) }
                        @if stat.count > 0.0 { span class="text-site-text-muted tabular-nums" { (number(stat.count)) } }
                    }
                }
            }
        }
    }
}
