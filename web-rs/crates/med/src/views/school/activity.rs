//! The Activity tab (`ActivityTab.tsx`): the category lines, the daily bars, one category's running total, and the
//! totals.

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::State;
use super::charts::{self, Zoom};
use super::controls::{self, CATEGORY_ORDER, CHARTED};
use super::data::{self, Activity, Detail, day, number};
use super::geometry;
use crate::query::use_query;
use crate::ui::MedEmpty;
use crate::ui::status::{Status, StatusIcon};
use crate::ui::{labels, when};

/// The sources that have a figure for any category, the reader's first, and each category's cells.
type Matrix = (Vec<&'static str>, Vec<MatrixRow>);
/// A category and its cell under each source: the total, and whether that source is its primary.
type MatrixRow = (String, Vec<Option<(f64, bool)>>);

/// Category by source (`engine/totals.ts`); a cell says its total and whether it is the primary.
fn totals_matrix(data: &Activity, prefer: &str) -> Matrix {
    let mut order = vec!["CYCLETRACK", "ADMIT", "SDN", "RMH", "MDAPPLICANTS"];
    order.sort_by_key(|s| *s != prefer);
    order.retain(|source| {
        data.types.iter().any(|t| t.sources.iter().any(|s| s.source == *source))
            || data.other_totals.iter().any(|o| o.sources.iter().any(|s| s.source == *source))
    });
    let mut rows: Vec<MatrixRow> = data
        .types
        .iter()
        .filter(|t| !t.sources.is_empty())
        .map(|t| {
            let cells = order
                .iter()
                .map(|source| {
                    let found = t.sources.iter().find(|s| s.source == *source)?;
                    Some((found.total, Some(&found.source) == t.primary.as_ref()))
                })
                .collect();
            (t.event_type.clone(), cells)
        })
        .collect();
    // Withdrawn and hold are totals only; their bold cell is the first source in that order.
    for other in data.other_totals.iter().filter(|o| !o.sources.is_empty()) {
        let primary = order.iter().find(|p| other.sources.iter().any(|s| s.source == **p));
        let cells = order
            .iter()
            .map(|source| {
                let found = other.sources.iter().find(|s| s.source == *source)?;
                Some((found.total, Some(source) == primary))
            })
            .collect();
        rows.push((other.event_type.clone(), cells));
    }
    (order, rows)
}

/// The last day the charts draw: today, or the cycle's last (August 31, when decisions end) once it is over.
fn chart_end(today: &str, cycle_year: i64, day_zero: &str) -> String {
    let end = today.min(&format!("{cycle_year}-08-31")).to_owned();
    if end.as_str() > day_zero { end } else { day_zero.to_owned() }
}

pub fn view(state: State, detail: Detail) -> AnyView {
    let t = use_t("medschools");
    let slug = state.slug;
    let program = state.program;
    let source = state.source;
    let cycle = Memo::new(move |_| state.search.with(|s| s.cycle));
    let query = use_query::<Activity>(move || {
        Some(data::activity_path(&slug.get_value(), program.get(), cycle.get(), source.param()))
    });
    // Zoomed windows stay while a toggle redraws the charts.
    let zooms: [Zoom; 3] = [RwSignal::new(None), RwSignal::new(None), RwSignal::new(None)];
    // Fixed per mount.
    let today = geometry::date_of((crate::web::now() / 86_400_000.0) as i64);
    let body = move || {
        if query.error.get().is_some() {
            return view! {
                <MedEmpty
                    title=t.s("school-activity-failed", "Could not load the activity.")
                    on_retry=Callback::new(move |()| query.refetch())
                />
            }
            .into_any();
        }
        let Some(data) = query.data.get() else {
            return controls::loading(
                t.s("school-activity-loading", "Loading the activity…"),
                view! { <div class="medapp-tab">{controls::chart_skeleton()} {controls::chart_skeleton()}</div> },
            );
        };
        if data.types.iter().all(|ty| ty.sources.is_empty()) {
            return view! { <MedEmpty title=t.s("school-activity-empty", "No reported events yet this cycle.") /> }
                .into_any();
        }
        content(state, &detail, &data, &today, zooms)
    };
    view! {
        <div
            class=move || if query.stale.get() && query.data.with(Option::is_some) {
                "medapp-swap medapp-stale"
            } else {
                "medapp-swap"
            }
            aria-busy=move || (query.stale.get() && query.data.with(Option::is_some)).then_some("true")
        >
            {body}
        </div>
    }
    .into_any()
}

fn content(state: State, detail: &Detail, data: &Activity, today: &str, zooms: [Zoom; 3]) -> AnyView {
    let t = use_t("medschools");
    let preferred = state.source.primary();
    let show = state.show.get();
    let (kind, daily) = state.search.with(|s| (s.kind, s.daily.clone()));
    let to = chart_end(today, data.cycle_year, &data.day_zero_on);

    let heading =
        t.s("school-activity-heading", "{{cycle}} cycle").replace("{{cycle}}", &data::cycle_label(data.cycle_year));

    let visible: Vec<String> = show.iter().filter(|s| CHARTED.contains(&s.as_str())).cloned().collect();
    let sources: Vec<String> =
        data.types.iter().filter(|ty| visible.contains(&ty.event_type)).filter_map(|ty| ty.primary.clone()).collect();
    let series = data
        .types
        .iter()
        .filter_map(|ty| {
            let main = ty.sources.iter().find(|s| Some(&s.source) == ty.primary.as_ref())?;
            let mut days: Vec<&data::DayCount> = main.days.iter().collect();
            days.sort_by(|a, b| a.date.cmp(&b.date));
            let mut sum = 0.0;
            let points = days
                .iter()
                .map(|d| {
                    sum += d.count;
                    (geometry::day_of_cycle(&d.date, &data.day_zero_on) as f64, sum)
                })
                .collect();
            Some((ty.event_type.clone(), points))
        })
        .collect();
    let categories = charts::category_lines(
        t.s("school-categories-title", "Cumulative reported events by category").to_owned(),
        series,
        &visible,
        sources,
        data.day_zero_on.clone(),
        &data.waves,
        controls::category_toggles(
            "lines",
            show,
            Callback::new(move |next| state.set_show(next)),
            t.s("category-toggles-label", "Show categories"),
            false,
        ),
        zooms[0],
    );

    // The "by day" chart stacks every category the address names, all of them when it names none.
    let daily: Vec<String> = CATEGORY_ORDER
        .iter()
        .filter(|c| daily.is_empty() || daily.iter().any(|d| d == *c))
        .map(|c| (*c).to_owned())
        .collect();
    let daily_series: Vec<(String, data::Series)> = daily
        .iter()
        .filter_map(|kind| {
            let ty = data.types.iter().find(|x| x.event_type == *kind)?;
            Some((kind.clone(), ty.main()?.clone()))
        })
        .collect();
    let daily_title = if let [one] = daily.as_slice() {
        t.s("school-daily-title", "{{type}} by day").replace("{{type}}", labels::event(one))
    } else {
        t.s("school-daily-title-many", "Reported events by day").to_owned()
    };
    let waves = if daily.iter().any(|d| d == "INTERVIEW") { data.waves.as_slice() } else { &[] };
    let by_day = charts::daily_bars(
        daily_title,
        daily_series,
        &data.day_zero_on,
        &to,
        waves,
        controls::category_toggles(
            "days",
            daily.clone(),
            Callback::new(move |next| state.set_daily(next)),
            t.s("category-toggles-daily-label", "Show categories by day"),
            true,
        ),
        zooms[1],
    );

    let chosen = data.types.iter().find(|ty| ty.event_type == kind);
    let primary = chosen.and_then(data::TypeSeries::main);
    let cumulative = match (chosen, primary) {
        (Some(chosen), Some(primary)) => {
            let mut all = vec![primary.clone()];
            all.extend(chosen.sources.iter().filter(|s| s.source != primary.source).cloned());
            let title = t.s("school-cumulative-title", "{{type}}, cumulative").replace("{{type}}", labels::event(kind));
            charts::cumulative_line(title, all, data.day_zero_on.clone(), &to, zooms[2])
        }
        _ => {
            let text = t
                .s("school-type-empty", "No reported {{type}} events yet this cycle.")
                .replace("{{type}}", &labels::event(kind).to_lowercase());
            view! { <p class="medapp-meta">{text}</p> }.into_any()
        }
    };
    let picker = controls::option_group(
        "med-activity-type",
        t.s("school-type-label", "Category"),
        kind,
        CHARTED.iter().map(|k| ((*k).to_owned(), labels::event(k))).collect(),
        Callback::new(move |next: String| state.set_kind(&next)),
    );
    let estimated = data.day_zero_estimated.then(|| {
        let text = t
            .s("school-day-zero-estimated", "Cycle start estimated as {{date}}.")
            .replace("{{date}}", &day(&data.day_zero_on, false));
        view! { <p class="medapp-meta">{text}</p> }
    });
    let unreported = data.unreported_program_source.as_ref().filter(|_| data.unreported_program > 0).map(|source| {
        let text = t
            .count(
                "school-unreported-program",
                "{{count}} reported event from {{source}} did not say a program and is in none of these figures.",
                "{{count}} reported events from {{source}} did not say a program and are in none of these figures.",
                data.unreported_program,
            )
            .replace("{{source}}", labels::source(source));
        view! { <p class="medapp-meta">{text}</p> }
    });
    let waves: Vec<(String, u64)> = data.waves.iter().map(|w| (w.date.clone(), w.count as u64)).collect();
    let links =
        controls::source_links(detail.links.iter().filter(|l| l.cycle_year.is_none_or(|y| y == data.cycle_year)));

    view! {
        <div class="medapp-tab">
            <h2 class="medapp-h2">{heading}</h2>
            <section class="medapp-section" aria-label=t.s("school-categories-section", "Categories")>
                {categories}
            </section>
            <when::WaveNote waves=waves />
            <section class="medapp-section" aria-label=t.s("school-daily-section", "By day")>
                {by_day}
            </section>
            <section class="medapp-section" aria-label=t.s("school-type-section", "One category by day")>
                <div class="medapp-controls">
                    <span class="medapp-label">{t.s("school-type-visible-label", "Category")}</span>
                    {picker}
                </div>
                {cumulative}
                {estimated}
            </section>
            {totals(data, preferred)}
            {unreported}
            {links}
        </div>
    }
    .into_any()
}

fn totals(data: &Activity, preferred: &str) -> AnyView {
    let t = use_t("medschools");
    let (sources, rows) = totals_matrix(data, preferred);
    let table = (!rows.is_empty()).then(|| {
        view! {
            <table class="medapp-table">
                <thead>
                    <tr>
                        <th scope="col">{t.s("school-totals-category", "Category")}</th>
                        {sources
                            .iter()
                            .map(|s| view! { <th scope="col" class="is-num">{labels::source_short(s)}</th> })
                            .collect_view()}
                    </tr>
                </thead>
                <tbody>
                    {rows
                        .into_iter()
                        .map(|(kind, cells)| {
                            let status = Status::of(&kind).unwrap_or(Status::Withdrawn);
                            let words = format!("medapp-status-text medapp-status--{}", status.stem());
                            view! {
                                <tr>
                                    <th scope="row">
                                        <span class="medapp-category-row">
                                            <StatusIcon status=status size="sm" />
                                            <span class=words>{labels::event(&kind)}</span>
                                        </span>
                                    </th>
                                    {cells
                                        .into_iter()
                                        .map(|cell| {
                                            let primary = cell.is_some_and(|c| c.1);
                                            let class = if primary { "is-num is-primary" } else { "is-num is-muted" };
                                            let content = match cell {
                                                Some((total, _)) => {
                                                    view! {
                                                        {number(total)}
                                                        {primary
                                                            .then(|| {
                                                                view! {
                                                                    <span class="sr-only">
                                                                        " " {t.s("school-totals-primary", "(primary)")}
                                                                    </span>
                                                                }
                                                            })}
                                                    }
                                                        .into_any()
                                                }
                                                None => {
                                                    view! {
                                                        <span aria-hidden="true">"\u{2013}"</span>
                                                        <span class="sr-only">
                                                            {t.s("school-totals-none", "No figure")}
                                                        </span>
                                                    }
                                                        .into_any()
                                                }
                                            };
                                            view! { <td class=class>{content}</td> }
                                        })
                                        .collect_view()}
                                </tr>
                            }
                        })
                        .collect_view()}
                </tbody>
            </table>
            <p class="medapp-meta">
                {t
                    .s(
                        "school-totals-note",
                        "Reported events this cycle. Bold marks the primary source, the one the daily chart draws.",
                    )}
            </p>
        }
    });
    view! {
        <section aria-labelledby="medschools-totals" class="medapp-section medapp-section--panel">
            <h2 id="medschools-totals" class="medapp-h2">
                {t.s("school-totals-title", "Totals this cycle")}
            </h2>
            {table}
        </section>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chart_stops_today_or_at_the_cycles_end() {
        assert_eq!(chart_end("2026-10-01", 2027, "2026-06-01"), "2026-10-01");
        assert_eq!(chart_end("2027-12-01", 2027, "2026-06-01"), "2027-08-31");
        assert_eq!(chart_end("2026-05-01", 2027, "2026-06-01"), "2026-06-01");
    }
}
