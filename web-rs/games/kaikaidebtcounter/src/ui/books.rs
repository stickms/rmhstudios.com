//! The analytics panel (`stats/DebtAnalytics.tsx`): the score, the tiles, the filter, the tabs and the table. Also the
//! score's dial, which the counter has too, and the atmosphere behind the page.

use kit::{Html, act, html, number, use_t};

use super::parts::{self, icon, icons, readout, row, swatch};
use super::{App, Msg, Snapshot, charts, words};
use crate::engine::credit::{self, BANDS, Inputs, MAX, MIN};
use crate::engine::debt::{
    ANNUAL_INTEREST_RATE, DAY_MS, category_index, fixed, format_compact, format_debt, format_share, n,
};
use crate::engine::stats::{Stats, closed, line_path, linear, time_to_reach, value_now};

pub fn backdrop(low_end: bool) -> Html {
    const PARALLELS: [f64; 4] = [0.34, 0.64, 0.87, 1.0];
    let ring = |ratio: f64, sign: f64| {
        let cy = if ratio == 1.0 { 0.0 } else { sign * (1.0 - ratio * ratio).sqrt() * 100.0 };
        html! { ellipse class="kd-atmos__ring" cx="0" cy=(n(cy)) rx=(n(ratio * 100.0)) ry=(n(ratio * 22.0)) {} }
    };
    html! {
        div class="kd-atmos" data-low-end[low_end] aria-hidden="true" {
            div class="kd-atmos__aura" {}
            div class="kd-atmos__aura kd-atmos__aura--reverse" {}
            svg class="kd-atmos__globe" viewBox="-110 -110 220 220" focusable="false" {
                circle class="kd-atmos__ring kd-atmos__ring--limb" cx="0" cy="0" r="100" {}
                @for angle in [0_i32, 30, 60, 90, 120, 150] {
                    ellipse class="kd-atmos__ring" cx="0" cy="0" rx="100" ry="100"
                        transform={ "rotate(" (angle) ") scale(" (n(f64::from(angle).to_radians().cos().abs() * 0.72 + 0.06)) " 1)" } {}
                }
                @for ratio in PARALLELS { (ring(ratio, 1.0)) }
                @for ratio in PARALLELS.into_iter().filter(|r| *r != 1.0) { (ring(ratio, -1.0)) }
            }
            div class="kd-atmos__sweep kd-atmos__sweep--1" {}
            div class="kd-atmos__sweep kd-atmos__sweep--2" {}
            div class="kd-atmos__veil" {}
        }
    }
}

fn on_dial(angle: f64, radius: f64) -> (f64, f64) {
    let a = angle.to_radians();
    (100.0 + a.cos() * radius, 100.0 + a.sin() * radius)
}

/// 300 at due west, 850 at due east.
pub fn angle(score: f64) -> f64 {
    180.0 + (score - MIN) / (MAX - MIN) * 180.0
}

/// The half-circle. Its needle, digits and band are painted by `browser` by the second tick; here they are as the
/// server's clock had them.
pub fn dial(id: &str, inputs: &Inputs, as_of: f64, volatility: f64, paused: bool, large: bool) -> Html {
    let t = use_t("c-kaikai-debt");
    // The first paint takes no stress-test: that is what React draws too.
    let initial = credit::score(inputs, as_of, 1.0);
    let band = credit::band(initial);
    let data = kit::json::write(&[
        inputs.basis,
        inputs.member_count,
        inputs.oldest_ms,
        inputs.categories,
        volatility,
        f64::from(u8::from(paused)),
    ])
    .unwrap_or_default();
    html! {
        div data-key=(id) id=(id) data-dial=(data) data-band=(band) class="kd-band flex flex-col items-center" {
            svg viewBox="0 0 200 124" class=(if large { "w-full max-w-[16rem]" } else { "w-full max-w-[13rem]" }) role="img" {
                title { (t.s("credit.gaugeTitle", "Credit score dial")) }
                desc { (t.s("credit.gaugeDesc", "A dial from 300 to 850 divided into five bands, with a needle at the current score.")) }
                g class="kd-dial" data-band=(band) {
                    @for (i, (name, from)) in BANDS.iter().enumerate().rev() {
                        @let to = BANDS.get(i + 1).map_or(MAX, |next| next.1);
                        @let start = on_dial(angle(*from) + 1.0, 82.0);
                        @let end = on_dial(angle(to) - 1.0, 82.0);
                        path class={ "kd-dial__arc kd-dial__arc--" (name) " kd-series-" (credit::band_series(name)) }
                            d={ "M" (n(start.0)) " " (n(start.1)) "A82 82 0 0 1 " (n(end.0)) " " (n(end.1)) }
                            stroke="currentColor" stroke-width="14" stroke-linecap="butt" fill="none" {}
                    }
                }
                g data-needle="" transform={ "rotate(" (n(angle(initial))) " 100 100)" } {
                    line x1="94" y1="100" x2="166" y2="100" class="stroke-site-text" stroke-width="3" stroke-linecap="round" {}
                }
                circle cx="100" cy="100" r="6" class="fill-site-text" {}
                text x="16" y="118" class="kd-chart__label" text-anchor="start" { "300" }
                text x="184" y="118" class="kd-chart__label" text-anchor="end" { "850" }
            }
            p class="flex items-baseline gap-2" aria-live="off" {
                span data-score="" class={ "kd-odometer font-display leading-none font-bold text-site-text tabular-nums " (if large { "text-[clamp(2.2rem,9vw,3rem)]" } else { "text-3xl" }) } { (initial.round() as i64) }
                span data-delta="" class="text-xs text-site-text-muted tabular-nums" { "+0.0" }
            }
            p class="mt-1 flex items-center gap-1.5 rounded-full bg-current/12 px-2.5 py-1 text-xs font-medium" {
                span class="text-site-text" {
                    @for (name, _) in BANDS { span class={ "kd-band__label kd-band__label--" (name) } { (words::band(t, name)) } }
                }
            }
        }
    }
}

/// The two paths of the rolling chart over the `span` that ends at `at`.
pub fn tape(inputs: &Inputs, at: f64, span: f64, volatility: f64) -> (String, String) {
    let x = linear(at - span, at, 44.0, 710.0);
    let y = linear(MIN, MAX, 160.0, 12.0);
    let points: Vec<(f64, f64)> =
        credit::sample(inputs, at, span, volatility).iter().map(|s| (x(s.0), y(s.1))).collect();
    let line = line_path(&points);
    let area = closed(&line, 710.0, 44.0, y(MIN));
    (line, area)
}

fn factor_label(id: &str) -> &'static str {
    let t = use_t("c-kaikai-debt");
    match id {
        "payment" => t.s("credit.factor.payment", "Payment history"),
        "utilization" => t.s("credit.factor.utilization", "Utilisation"),
        "age" => t.s("credit.factor.age", "Length of history"),
        "mix" => t.s("credit.factor.mix", "Credit mix"),
        _ => t.s("credit.factor.inquiries", "New accounts"),
    }
}

fn factor_value(factor: &credit::Factor) -> String {
    let t = use_t("c-kaikai-debt");
    match factor.id {
        "payment" => t.s("credit.value.payment", "never, not once").to_owned(),
        "utilization" => t
            .with(
                "credit.value.utilization",
                "{{percent}} of a $500 limit",
                &[("percent", &format_share(factor.value))],
            )
            .into_owned(),
        "age" => {
            let years = fixed(factor.value, 1);
            let english = if years == "1.0" { "{{years}} year on file" } else { "{{years}} years on file" };
            t.with("credit.value.age", english, &[("years", &years)]).into_owned()
        }
        "mix" => t
            .with("credit.value.mix", "{{count}} of 8 kinds of debt", &[("count", &(factor.value.round() as i64))])
            .into_owned(),
        _ => t
            .with(
                "credit.value.inquiries",
                "{{count}} opened in his name",
                &[("count", &(factor.value.round() as i64))],
            )
            .into_owned(),
    }
}

fn mini(label: &str, value: &str) -> Html {
    html! {
        div class="flex flex-col gap-0.5 px-2.5 py-2" {
            dt class="text-xs text-site-text-muted" { (label) }
            dd class="font-display text-sm font-semibold text-site-text tabular-nums" { (value) }
        }
    }
}

fn score_panel(app: &App, inputs: &Inputs, as_of: f64) -> Html {
    let t = use_t("c-kaikai-debt");
    let span = credit::WINDOWS[app.window];
    let summary = app.summary_at;
    let score = credit::score(inputs, summary, app.volatility);
    let samples = credit::sample(inputs, summary, span, app.volatility);
    let (min, max, mean, stdev) = credit::stats(&samples);
    let band = credit::band(score);
    let (line, area) = tape(inputs, as_of, credit::WINDOWS[1], 1.0);
    let y = linear(MIN, MAX, 160.0, 12.0);
    let data = kit::json::write(&[
        inputs.basis,
        inputs.member_count,
        inputs.oldest_ms,
        inputs.categories,
        app.volatility,
        f64::from(u8::from(app.paused)),
        span,
    ])
    .unwrap_or_default();
    let whole = |v: f64| (v.round() as i64).to_string();
    let at_x = |at: f64| 44.0 + 666.0 * (1.0 - (summary - at) / span);
    html! {
        section data-key="score" class="rule-section flex flex-col gap-4" {
            div class="flex flex-wrap items-start justify-between gap-3" {
                div class="flex min-w-0 flex-col gap-0.5" {
                    h3 class="font-display text-base font-semibold text-site-text" { (t.s("credit.title", "Live credit score")) }
                    p class="max-w-prose text-xs text-pretty text-site-text-muted" {
                        (t.s("credit.hint", "Recomputed continuously from the books, and about as stable as his finances. Everyone watching sees the same number at the same instant — it is a function of the clock, not a random walk in your tab."))
                    }
                }
                div class="flex shrink-0 flex-wrap items-center gap-2" {
                    (parts::toggle(app.paused, None, &Msg::Pause, html! {
                        (icon(if app.paused { icons::PLAY } else { icons::PAUSE }, "size-3.5"))
                        (if app.paused { t.s("credit.resume", "Resume") } else { t.s("credit.pause", "Freeze") })
                    }))
                }
            }
            div class="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,260px)_minmax(0,1fr)]" {
                div class="flex flex-col items-center gap-2" {
                    (dial("kd-dial-panel", inputs, as_of, app.volatility, app.paused, true))
                    p class="sr-only" {
                        (t.with("credit.screenReader", "Kaikai’s credit score is approximately {{score}}, rated {{band}}. It has moved between {{min}} and {{max}} over the last window. The figure updates continuously.",
                            &[("score", &whole(score)), ("band", &words::band(t, band)), ("min", &whole(min)), ("max", &whole(max))]))
                    }
                }
                div class="flex min-w-0 flex-col gap-2" {
                    div class="flex flex-col gap-2 sm:flex-row sm:items-center" {
                        @let minutes: Vec<String> = [1, 5, 15].iter().map(|m| t.with("credit.windowMinutes", "{{count}}m", &[("count", m)]).into_owned()).collect();
                        (parts::tabs("kd-window", t.s("credit.windowLabel", "How much history to show"), true, "w-full sm:w-64", app.window, &[
                            ("60000", &minutes[0]), ("300000", &minutes[1]), ("900000", &minutes[2]), ("3600000", t.s("credit.windowHour", "1h")),
                        ], Msg::Window))
                        div class="flex min-w-0 flex-1 items-center gap-2" {
                            label for="kd-credit-volatility" class="shrink-0 text-xs text-site-text-muted" {
                                (icon(icons::ZAP, "mr-1 inline size-3.5"))
                                (t.s("credit.stress", "Stress test"))
                            }
                            (parts::slider(t.s("credit.stress", "Stress test"), Some("kd-credit-volatility"), (app.volatility * 100.0).round(), 0.0, 300.0, 5.0, "", &Msg::Volatility("$value".into())))
                            span class="w-9 shrink-0 text-right text-xs text-site-text-muted tabular-nums" { (fixed(app.volatility, 1)) "×" }
                        }
                    }
                    div class="relative" {
                        svg id="kd-tape" data-tape=(data) viewBox="0 0 720 180" class="kd-chart" role="img" data-pointer="credit" {
                            title { (t.s("credit.chartTitle", "Credit score, recently")) }
                            desc { (t.s("credit.chartDesc", "A line chart of the credit score over the selected time window.")) }
                            @for value in [MIN, 480.0, 580.0, 670.0, 800.0, MAX] {
                                g {
                                    line class="kd-chart__grid" x1="44" x2="710" y1=(n(y(value))) y2=(n(y(value))) {}
                                    text class="kd-chart__label" x="36" y=(n(y(value))) text-anchor="end" dominant-baseline="middle" { (n(value)) }
                                }
                            }
                            g class={ "kd-series-" (credit::band_series(band)) } {
                                path data-area="" class="kd-chart__area" d=(area) {}
                                path data-line="" class="kd-chart__line" d=(line) {}
                            }
                            @if let Some((at, _)) = app.scrub {
                                line class="kd-chart__crosshair" x1=(n(at_x(at))) x2=(n(at_x(at))) y1="12" y2="160" {}
                            }
                        }
                        @if let Some((at, value)) = app.scrub {
                            (readout(at_x(at) / 720.0, y(value) / 180.0, html! {
                                (row(None, t.s("credit.readoutScore", "Score"), &whole(value)))
                                (row(None, t.s("credit.readoutAgo", "Seconds ago"), &number(((summary - at) / 1000.0).round())))
                            }))
                        }
                    }
                    dl class="grid grid-cols-2 gap-2 sm:grid-cols-4" {
                        (mini(t.s("credit.stat.low", "Window low"), &whole(min)))
                        (mini(t.s("credit.stat.high", "Window high"), &whole(max)))
                        (mini(t.s("credit.stat.mean", "Mean"), &whole(mean)))
                        (mini(t.s("credit.stat.sigma", "Volatility (σ)"), &fixed(stdev, 1)))
                    }
                }
            }
            div class="flex flex-col gap-2" {
                h4 class="flex items-center gap-1.5 text-xs font-medium text-site-text-muted" {
                    (icon(icons::ACTIVITY, "size-3.5"))
                    (t.s("credit.factors", "What is dragging it down"))
                }
                ul class="flex flex-col gap-2" {
                    @for factor in credit::factors(inputs, summary) {
                        @let points = factor.penalty.round() as i64;
                        li data-key=(factor.id) class="flex flex-col gap-1" {
                            div class="flex flex-wrap items-baseline justify-between gap-x-3 text-xs" {
                                span class="text-site-text" {
                                    (factor_label(factor.id)) " "
                                    span class="text-site-text-muted" { (format_share(factor.weight)) }
                                }
                                span class="text-site-text-muted" { (factor_value(&factor)) }
                                span class="shrink-0 font-medium text-site-text tabular-nums" {
                                    (t.with("credit.penalty", if points == 1 { "−{{points}} pt" } else { "−{{points}} pts" }, &[("points", &points), ("count", &points)]))
                                }
                            }
                            div class="h-1.5 w-full overflow-hidden rounded-full bg-site-surface-active" aria-hidden="true" {
                                div class={ "h-full rounded-full bg-current transition-[width] duration-site kd-series-" (if factor.health > 0.5 { 2 } else if factor.health > 0.2 { 4 } else { 7 }) }
                                    style={ "width:" (n((factor.health * 100.0).max(1.5))) "%" } {}
                            }
                        }
                    }
                }
                p class="text-xs text-pretty text-site-text-muted" {
                    (t.s("credit.utilisationNote", "Utilisation is measured against a notional $500 limit — a limit large enough for the ratio to ever fall under 100% is a limit nobody would extend to this borrower. Payment history is not an estimate: there is no repayment path in this system at all, so “never” is the literal state of the data."))
                }
            }
        }
    }
}

/// The next power of ten of dollars past the total.
fn milestone(cents: f64) -> f64 {
    10_f64.powf(((cents / 100.0).max(1.0).log10() + 0.0001).ceil()) * 100.0
}

fn tile(glyph: &'static str, label: &str, value: &str, detail: &str) -> Html {
    html! {
        div class="flex flex-col gap-1 px-2.5 py-2.5 sm:px-3 sm:py-3" {
            dt class="flex items-center gap-1.5 text-xs text-site-text-muted" {
                (icon(glyph, "size-3.5 shrink-0"))
                span class="min-w-0 truncate" { (label) }
            }
            dd class="font-display text-lg leading-tight font-semibold text-site-text tabular-nums" { (value) }
            p class="text-xs text-pretty text-site-text-muted" { (detail) }
        }
    }
}

/// The numbers that are not charts, of the filter when one is on.
fn tiles(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let mut totals = books.totals.clone();
    if app.filter.iter().any(|on| *on) {
        let on: Vec<_> = books.categories.iter().filter(|c| app.filter[category_index(&c.category)]).collect();
        totals.count = on.iter().map(|c| c.count).sum();
        totals.principal_cents = on.iter().map(|c| c.principal_cents).sum();
        totals.basis_cents = on.iter().map(|c| c.basis_cents).sum();
    }
    let total = value_now(totals.basis_cents, app.now);
    let next = milestone(total);
    let at = time_to_reach(totals.basis_cents, next);
    let days = ((books.span.newest_ms - books.span.oldest_ms) / DAY_MS).max(1.0);
    let used = books.categories.iter().filter(|c| c.count > 0.0).count();
    let interest = (total - totals.principal_cents).max(0.0);
    let years = fixed(days / 365.2425, 1);
    let m = &books.moments;
    let largest = books.largest.first();
    html! {
        dl class="grid grid-cols-2 gap-2 sm:grid-cols-3 sm:gap-3 lg:grid-cols-4" {
            (tile(icons::COINS, t.s("stats.tile.balance", "Compounded balance"), &format_debt(total),
                &t.with("stats.tile.balanceDetail", "{{principal}} of it was actually spent", &[("principal", &format_compact(totals.principal_cents))])))
            (tile(icons::TRENDING_UP, t.s("stats.tile.interest", "Pure interest"), &format_debt(interest),
                &t.with("stats.tile.interestDetail", "{{share}} of what he owes never bought anything", &[("share", &format_share(interest / total.max(1.0)))])))
            (tile(icons::SIGMA, t.s("stats.tile.lines", "Lines on the books"), &number(totals.count),
                &t.with("stats.tile.linesDetail", "{{rate}} a day across the whole archive", &[("rate", &fixed(totals.count / days, 1))])))
            (tile(icons::USERS, t.s("stats.tile.people", "People involved"), &number(totals.creditor_count),
                &t.with("stats.tile.peopleDetail", "{{authors}} of them logged something themselves", &[("authors", &(totals.contributor_count as i64))])))
            (tile(icons::RULER, t.s("stats.tile.median", "Median debt"), &format_debt(m.p50_cents),
                &t.with("stats.tile.medianDetail", "Mean {{mean}} · 99th {{p99}}", &[("mean", &format_compact(m.mean_cents)), ("p99", &format_compact(m.p99_cents))])))
            (tile(icons::SCALE, t.s("stats.tile.gini", "Gini coefficient"), &fixed(m.gini, 3),
                t.s("stats.tile.giniDetail", "0 = every debt identical, 1 = one debt is all of it")))
            (tile(icons::ACTIVITY, t.s("stats.tile.spread", "Spread"), &format_compact(m.stdev_cents),
                &t.with("stats.tile.spreadDetail", "Standard deviation · HHI {{hhi}}", &[("hhi", &fixed(m.hhi, 4))])))
            (tile(icons::LAYERS, t.s("stats.tile.categories", "Kinds of debt"), &[used.to_string().as_str(), "/8"].concat(),
                t.s("stats.tile.categoriesDetail", "Categories he has managed to owe money in")))
            (tile(icons::GAUGE, t.s("stats.tile.rate", "Rate"), &[((ANNUAL_INTEREST_RATE * 100.0).round() as i64).to_string().as_str(), "%"].concat(),
                t.s("stats.tile.rateDetail", "Compounded continuously, forever, from the moment each line lands")))
            (tile(icons::CALENDAR_CLOCK, &t.with("stats.tile.milestone", "Passes {{amount}}", &[("amount", &format_compact(next))]),
                &at.map_or_else(|| t.s("stats.tile.milestoneNever", "never").to_owned(), words::day),
                t.s("stats.tile.milestoneDetail", "Solved from today’s books — nobody has to add a thing")))
            (tile(icons::CALENDAR_CLOCK, t.s("stats.tile.span", "Archive covers"),
                &t.with("stats.tile.spanValue", if years == "1.0" { "{{years}} year" } else { "{{years}} years" }, &[("years", &years)]),
                t.s("stats.tile.spanDetail", "Oldest recovered receipt to the newest line")))
            (tile(icons::COINS, t.s("stats.tile.largest", "Biggest single line"), &format_debt(largest.map_or(0.0, |e| e.amount_cents)),
                largest.map_or_else(|| t.s("stats.tile.largestNone", "Nothing yet"), |e| e.item.as_str())))
        }
    }
}

fn source_split(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let of = |name: &str| {
        books
            .sources
            .iter()
            .find(|s| s.source == name)
            .map_or((0.0, 0.0), |s| (value_now(s.basis_cents, app.now), s.count))
    };
    let (member, ledger) = (of("member"), of("ledger"));
    let share = member.0 / (member.0 + ledger.0).max(1.0);
    let entry = |colour: usize, label: &str, cents: f64, count: f64| {
        html! {
            div class="flex flex-col gap-0.5" {
                dt class="flex items-center gap-1.5 text-site-text-muted" { (swatch(colour)) (label) }
                dd class="font-medium text-site-text tabular-nums" { (format_debt(cents)) " · " (number(count)) }
            }
        }
    };
    html! {
        div class="flex flex-col gap-2" {
            div class="flex h-3 w-full gap-0.5 overflow-hidden rounded-full" aria-hidden="true" {
                span class="h-full rounded-full bg-current kd-series-4" style={ "width:" (n((share * 100.0).max(1.0))) "%" } {}
                span class="h-full flex-1 rounded-full bg-current kd-series-1" {}
            }
            dl class="grid grid-cols-2 gap-2 text-xs" {
                (entry(4, t.s("stats.source.member", "Put there by people"), member.0, member.1))
                (entry(1, t.s("stats.source.ledger", "Recovered from his history"), ledger.0, ledger.1))
            }
        }
    }
}

fn table(app: &App, books: &Stats) -> Html {
    let t = use_t("c-kaikai-debt");
    let total = value_now(books.totals.basis_cents, app.now).max(1.0);
    let head = |label: &str, class: &str| html! { th scope="col" class=(class) { (label) } };
    let cell = |class: &str, value: &str| html! { td class=(class) { (value) } };
    let muted = "py-1.5 pr-3 text-right text-site-text-muted tabular-nums";
    let right = "py-1.5 pr-3 text-right font-medium";
    html! {
        div data-key="table" class="rule-section flex flex-col gap-3" {
            div class="flex flex-col gap-0.5" {
                h3 class="font-display text-sm font-semibold text-site-text" { (t.s("stats.table.title", "Every number on this page")) }
                p class="text-xs text-pretty text-site-text-muted" { (t.s("stats.table.hint", "The same figures the charts are drawn from. Colour is never the only thing telling you which row is which.")) }
            }
            div class="overflow-x-auto" {
                table class="w-full min-w-[34rem] border-collapse text-left text-xs" {
                    caption class="sr-only" { (t.s("stats.table.caption", "Debt by category: compounded value, face value, line count and share.")) }
                    thead {
                        tr class="text-site-text-muted" {
                            (head(t.s("stats.table.category", "Category"), "py-1.5 pr-3 font-medium"))
                            (head(t.s("stats.readout.worthNow", "Worth now"), right))
                            (head(t.s("stats.readout.faceValue", "Face value"), right))
                            (head(t.s("stats.readout.lines", "Lines"), right))
                            (head(t.s("stats.table.biggest", "Biggest"), right))
                            (head(t.s("stats.readout.share", "Share"), "py-1.5 text-right font-medium"))
                        }
                    }
                    tbody {
                        @for stat in &books.categories {
                            @let i = category_index(&stat.category);
                            @let value = value_now(stat.basis_cents, app.now);
                            tr data-key=(stat.category) class="border-t border-site-border" {
                                th scope="row" class="py-1.5 pr-3 font-normal text-site-text" {
                                    span class="flex items-center gap-1.5" { (swatch(i)) (words::category(t, i)) }
                                }
                                (cell("py-1.5 pr-3 text-right text-site-text tabular-nums", &format_debt(value)))
                                (cell(muted, &format_debt(stat.principal_cents)))
                                (cell(muted, &number(stat.count)))
                                (cell(muted, &format_debt(stat.max_cents)))
                                (cell("py-1.5 text-right text-site-text-muted tabular-nums", &format_share(value / total)))
                            }
                        }
                    }
                    tfoot {
                        tr class="border-t border-site-border font-medium text-site-text" {
                            th scope="row" class="py-1.5 pr-3 text-left" { (t.s("stats.table.total", "Total")) }
                            (cell("py-1.5 pr-3 text-right tabular-nums", &format_debt(total)))
                            (cell("py-1.5 pr-3 text-right tabular-nums", &format_debt(books.totals.principal_cents)))
                            (cell("py-1.5 pr-3 text-right tabular-nums", &number(books.totals.count)))
                            (cell("py-1.5 pr-3 text-right tabular-nums", &format_debt(books.largest.first().map_or(0.0, |e| e.amount_cents))))
                            (cell("py-1.5 text-right tabular-nums", "100%"))
                        }
                    }
                }
            }
        }
    }
}

fn skeleton(class: &str) -> Html {
    let radius = if class.contains("rounded") { "" } else { "rounded-site-sm " };
    html! { div data-slot="skeleton" class={ (radius) "bg-site-bg-subtle " (class) } {} }
}

fn waiting(inner: Html) -> Html {
    html! {
        div class="rule-section flex flex-col gap-3" {
            div class="flex flex-col gap-0.5" {
                div class="flex h-5 items-center" { (skeleton("h-3.5 w-40")) }
                div class="flex h-4 items-center" { (skeleton("h-3 w-64 max-w-full")) }
            }
            (inner)
        }
    }
}

fn pending(tab: usize) -> Html {
    let plot = |ratio: &str| html! { div data-slot="skeleton" class="rounded-site-sm bg-site-bg-subtle w-full" style={ "aspect-ratio:" (ratio) } {} };
    html! {
        div data-key="pending" aria-hidden="true" class="flex flex-col gap-3 sm:gap-4" {
            @if tab == 0 {
                (waiting(plot("720 / 300")))
                div class="grid grid-cols-1 gap-3 sm:gap-4 lg:grid-cols-2" {
                    @for _ in 0..2 {
                        (waiting(html! {
                            div class="flex flex-col gap-1.5" {
                                @for _ in 0..4 {
                                    div class="flex flex-col gap-1" {
                                        div class="flex h-5 items-center gap-2" {
                                            (skeleton("size-5 shrink-0 rounded-full"))
                                            (skeleton("h-3 w-28"))
                                            (skeleton("ms-auto h-3 w-14"))
                                        }
                                        (skeleton("h-1.5 w-full"))
                                    }
                                }
                            }
                        }))
                    }
                }
            } @else if tab == 1 {
                (waiting(plot("720 / 300"))) (waiting(plot("720 / 360"))) (waiting(plot("720 / 260")))
            } @else if tab == 2 {
                (waiting(plot("720 / 260")))
            } @else if tab < 6 {
                (waiting(skeleton(if tab == 5 { "kd-stage kd-stage--globe" } else { "kd-stage" })))
            } @else {
                (waiting(html! {
                    div class="flex flex-col" {
                        @for _ in 0..8 {
                            div class="flex h-7 items-center gap-3 border-t border-site-border" {
                                (skeleton("h-3 w-28")) (skeleton("ms-auto h-3 w-16")) (skeleton("h-3 w-12"))
                            }
                        }
                    }
                }))
            }
        }
    }
}

pub fn panel(app: &App, snap: &Snapshot) -> Html {
    let t = use_t("c-kaikai-debt");
    let books = app.books();
    let or = |a: f64, b: f64| if a == 0.0 { b } else { a };
    let inputs = Inputs {
        basis: or(books.totals.basis_cents, app.boot.0),
        member_count: or(books.totals.member_entry_count, app.boot.1),
        oldest_ms: books.span.oldest_ms,
        categories: books.categories.iter().filter(|c| c.count > 0.0).count() as f64,
    };
    let chosen = app.filter.iter().filter(|on| **on).count();
    let names = ["overview", "composition", "rhythm", "terrain", "hyper", "globe", "table"];
    let tab = app.tab.min(6);
    html! {
        section data-key="books" class="flex flex-col gap-3 sm:gap-4" aria-labelledby="kd-analytics-title" {
            div class="flex flex-col gap-1" {
                h2 id="kd-analytics-title" class="font-display text-xl font-semibold text-site-text" { (t.s("stats.title", "The books, in detail")) }
                p class="max-w-prose text-sm text-pretty text-site-text-muted" {
                    (t.s("stats.lede", "Every figure below is a basis, not a total — the browser compounds it against the clock, so these charts keep growing while you read them, exactly like the counter at the top. Pick a category to filter everything at once."))
                }
            }
            (score_panel(app, &inputs, snap.as_of_ms))
            (tiles(app, &books))
            div class="rule-section flex flex-col gap-3" {
                div class="flex flex-wrap items-baseline justify-between gap-2" {
                    h3 class="text-xs font-medium text-site-text-muted" { (t.s("stats.filter.title", "Filter every chart")) }
                    @if chosen > 0 {
                        button type="button" data-slot="button" data-variant="ghost" data-size="xs" class=(parts::button_class(parts::Look::Ghost, true)) data-do=(act(&Msg::ClearFilter)) {
                            (t.with("stats.filter.clear", "Clear ({{count}} selected)", &[("count", &chosen)]))
                        }
                    }
                }
                (charts::legend(app, &books, t.s("stats.filter.legend", "Debt categories")))
                (source_split(app, &books))
            }
            (parts::tabs("kd-analytics", t.s("stats.tabsLabel", "How to look at the books"), false, "", tab, &[
                (names[0], t.s("stats.tab.overview", "Overview")),
                (names[1], t.s("stats.tab.composition", "Composition")),
                (names[2], t.s("stats.tab.rhythm", "Rhythm")),
                (names[3], t.s("stats.tab.terrain", "3D")),
                (names[4], t.s("stats.tab.hyper", "4D")),
                (names[5], t.s("stats.tab.globe", "Globe")),
                (names[6], t.s("stats.tab.table", "Table")),
            ], Msg::Tab))
            @if app.stats_pending {
                (pending(tab))
            } @else {
                div data-key={ "panel-" (names[tab]) } role="tabpanel" id={ "kd-analytics-panel-" (names[tab]) } aria-labelledby={ "kd-analytics-tab-" (names[tab]) }
                    class="flex flex-col gap-3 sm:gap-4 arrive" {
                    @match tab {
                        0 => { (charts::overview(app, &books)) }
                        1 => { (charts::composition(app, &books)) }
                        2 => { (charts::week(app, &books)) }
                        3..=5 => { (app.scene.borrow().view()) }
                        _ => { (table(app, &books)) }
                    }
                }
            }
            @if app.stats_error {
                p class="surface-field rounded-site-sm p-3 text-sm text-site-text-muted" {
                    (t.s("stats.error", "The books would not open just now. The counter and the log are unaffected — try again in a moment."))
                }
            }
        }
    }
}
