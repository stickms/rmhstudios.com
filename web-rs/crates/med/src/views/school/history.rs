//! The History tab (`HistoryTab.tsx`, `ArrivalsSection.tsx`): one source's running total per cycle, and when in the
//! week and the day results arrive.

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::State;
use super::charts::{self, Zoom};
use super::controls::{self, CHARTED};
use super::data::{self, Arrivals, Detail, History, day, number};
use crate::query::use_query;
use crate::ui::{MedEmpty, labels};

const PRIMARY_ORDER: [&str; 5] = ["CYCLETRACK", "ADMIT", "SDN", "RMH", "MDAPPLICANTS"];

/// `overlaySource`: of `cycles` (newest first, each its sources), the source the newest and an earlier one both have,
/// the reader's first; else one the newest has.
pub fn overlay_source(cycles: &[Vec<&str>], prefer: &str) -> Option<&'static str> {
    let (newest, earlier) = cycles.split_first()?;
    let mut order = PRIMARY_ORDER;
    order.sort_by_key(|s| *s != prefer);
    let in_newest = |s: &&&str| newest.contains(*s);
    order
        .iter()
        .find(|s| in_newest(s) && earlier.iter().any(|c| c.contains(*s)))
        .or_else(|| order.iter().find(in_newest))
        .copied()
}

pub fn view(state: State, detail: Detail) -> AnyView {
    let t = use_t("medschools");
    let slug = state.slug;
    let program = state.program;
    let kind = Memo::new(move |_| state.search.with(|s| s.kind));
    let query = use_query::<History>(move || Some(data::history_path(&slug.get_value(), program.get(), kind.get())));
    let zoom: Zoom = RwSignal::new(None);

    // Newest first.
    let cycles = move || {
        let mut cycles = query.data.get().map(|d| d.cycles.clone()).unwrap_or_default();
        cycles.sort_by_key(|c| std::cmp::Reverse(c.cycle_year));
        cycles
    };
    // The address's source where it has data, else the automatic pick, which the header's choice leads.
    let chosen = move |cycles: &[data::Cycle]| -> Option<String> {
        let has = |s: &str| cycles.iter().any(|c| c.sources.iter().any(|x| x.source == s));
        let named = state.search.with(|s| s.source.clone()).filter(|s| has(s));
        let preferred = state.source.primary();
        named.or_else(|| {
            let sources: Vec<Vec<&str>> =
                cycles.iter().map(|c| c.sources.iter().map(|s| s.source.as_str()).collect()).collect();
            overlay_source(&sources, preferred).map(str::to_owned)
        })
    };

    // The program and category choices need no data, so they work while the history loads.
    let choices = move || {
        let kind = kind.get();
        let cycles = cycles();
        let options: Vec<(String, &'static str)> = PRIMARY_ORDER
            .iter()
            .filter(|s| cycles.iter().any(|c| c.sources.iter().any(|x| x.source == **s)))
            .map(|s| ((*s).to_owned(), labels::source(s)))
            .collect();
        let sources = chosen(&cycles).filter(|_| options.len() > 1).map(|chosen| {
            controls::option_group(
                "med-history-source",
                t.s("school-source-label", "Source"),
                &chosen,
                options,
                Callback::new(move |next: String| state.set_source(&next)),
            )
        });
        view! {
            {state.program_control()}
            {controls::option_group(
                "med-history-type",
                t.s("school-type-label", "Category"),
                kind,
                CHARTED.iter().map(|k| ((*k).to_owned(), labels::event(k))).collect(),
                Callback::new(move |next: String| state.set_kind(&next)),
            )}
            {sources}
        }
    };

    let body = move || {
        if query.data.with(Option::is_none) {
            return controls::loading(
                t.s("school-history-loading", "Loading the history…"),
                controls::chart_skeleton(),
            );
        }
        let cycles = cycles();
        let chosen = chosen(&cycles);
        let lines: Vec<(data::Cycle, Vec<data::Point>)> = chosen
            .as_ref()
            .map(|chosen| {
                cycles
                    .iter()
                    .filter_map(|c| {
                        let s = c.sources.iter().find(|s| s.source == *chosen)?;
                        Some((c.clone(), s.points.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let overlay = match chosen.filter(|_| !lines.is_empty()) {
            None => {
                view! { <MedEmpty title=t.s("school-history-empty", "No earlier cycles have data yet.") /> }.into_any()
            }
            Some(chosen) => {
                let estimated: Vec<String> =
                    lines.iter().filter(|l| l.0.day_zero_estimated).map(|l| l.0.cycle_year.to_string()).collect();
                let note = (!estimated.is_empty()).then(|| {
                    let text = t
                        .s("school-history-estimated", "{{year}}: cycle start estimated as June 1.")
                        .replace("{{year}}", &estimated.join(", "));
                    view! { <p class="medapp-meta">{text}</p> }
                });
                let links = lines
                    .iter()
                    .map(|l| {
                        controls::source_links(detail.links.iter().filter(|k| k.cycle_year == Some(l.0.cycle_year)))
                    })
                    .collect_view();
                let shared = controls::source_links(detail.links.iter().filter(|l| l.cycle_year.is_none()));
                let title = t
                    .s("school-history-title", "{{type}} by cycle")
                    .replace("{{type}}", labels::event(kind.get_untracked()));
                let chart = charts::cycle_overlay(title, lines.into_iter().take(4).collect(), &chosen, zoom);
                view! {
                    {chart}
                    <div>{note} {links} {shared}</div>
                }
                .into_any()
            }
        };
        view! {
            <div
                class=move || if query.stale.get() { "medapp-swap medapp-stale" } else { "medapp-swap" }
                aria-busy=move || query.stale.get().then_some("true")
            >
                <div class="medapp-tab">{overlay} <ArrivalsSection state=state /></div>
            </div>
        }
        .into_any()
    };

    view! {
        <div class="medapp-tab">
            <div class="medapp-controls">{choices}</div>
            {move || {
                if query.error.get().is_some() {
                    view! {
                        <MedEmpty
                            title=t.s("school-history-failed", "Could not load the history.")
                            on_retry=Callback::new(move |()| query.refetch())
                        />
                    }
                        .into_any()
                } else {
                    body()
                }
            }}
        </div>
    }
    .into_any()
}

/// The names of a weekday (0 is Monday): long, and the letter under its bar.
fn weekday(index: usize) -> (String, String) {
    #[cfg(feature = "hydrate")]
    {
        // 2024-01-01 was a Monday.
        let at = js_sys::Date::new(&(1_704_110_400_000.0 + index as f64 * 86_400_000.0).into());
        let say = |width: &str| {
            let options = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&options, &"weekday".into(), &width.into());
            let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &"UTC".into());
            String::from(at.to_locale_date_string(site_ui::i18n::Locale::current().code, &options))
        };
        (say("long"), say("narrow"))
    }
    #[cfg(not(feature = "hydrate"))]
    {
        const NAMES: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        let name = NAMES[index % 7];
        (name.to_owned(), name[..1].to_owned())
    }
}

fn hour(hour: usize) -> String {
    #[cfg(feature = "hydrate")]
    {
        let at = js_sys::Date::new(&(1_704_067_200_000.0 + hour as f64 * 3_600_000.0).into());
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"hour".into(), &"numeric".into());
        let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &"UTC".into());
        at.to_locale_time_string_with_options(site_ui::i18n::Locale::current().code, &options).into()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let twelve = match hour % 12 {
            0 => 12,
            h => h,
        };
        format!("{twelve}\u{202f}{}", if hour < 12 { "AM" } else { "PM" })
    }
}

/// Fewer events than this and the chart is hidden: a histogram of a handful of points is a list of people.
const ARRIVALS_MIN: f64 = 10.0;

#[component]
fn ArrivalsSection(state: State) -> impl IntoView {
    let t = use_t("medschools");
    let slug = state.slug;
    let program = state.program;
    let kind = Memo::new(move |_| state.search.with(|s| s.kind));
    let query = use_query::<Arrivals>(move || Some(data::arrivals_path(&slug.get_value(), program.get(), kind.get())));
    let zooms: [Zoom; 2] = [RwSignal::new(None), RwSignal::new(None)];
    move || {
        let data = query.data.get()?;
        if data.total < ARRIVALS_MIN {
            return None;
        }
        let kind = kind.get_untracked();
        let color = charts::category_style(kind).0;
        let category = labels::event(kind);
        let zone = t.s("arrivals-zone", "US Eastern time");
        let unit = t.s("arrivals-unit", "Reported events, {{zone}}").replace("{{zone}}", zone);
        let sources = t.s("arrivals-sources", "Sources: Admit.org, Student Doctor Network");
        let count_head = t.s("chart-count", "Reported events").to_owned();
        let weekdays = data
            .weekdays
            .iter()
            .enumerate()
            .map(|(i, count)| {
                let (long, narrow) = weekday(i);
                (long, Some(narrow), *count)
            })
            .collect();
        let by_day = charts::arrival_bars(
            t.s("arrivals-weekday-title", "{{type}} by day of the week").replace("{{type}}", category),
            weekdays,
            color,
            &unit,
            sources,
            [t.s("arrivals-weekday", "Day").to_owned(), count_head.clone()],
            zooms[0],
        );
        // A tick every six hours: the phone plot is too narrow for more.
        let hours =
            data.hours.iter().enumerate().map(|(h, count)| (hour(h), (h % 6 == 0).then(|| hour(h)), *count)).collect();
        let by_hour = charts::arrival_bars(
            t.s("arrivals-hour-title", "{{type}} by hour of the day").replace("{{type}}", category),
            hours,
            color,
            &unit,
            sources,
            [t.s("arrivals-hour", "Hour").to_owned(), count_head],
            zooms[1],
        );
        let cycles = (!data.cycles.is_empty()).then(|| {
            view! {
                <div class="medapp-section medapp-section--panel">
                    <h3 class="medapp-h3">
                        {t.s("arrivals-typical", "Typical dates by cycle ({{zone}})").replace("{{zone}}", zone)}
                    </h3>
                    <ul class="medapp-list medapp-list--between">
                        {data
                            .cycles
                            .iter()
                            .map(|c| {
                                let row = t
                                    .s(
                                        "arrivals-cycle-row",
                                        "First report {{first}} · Half reported by {{median}} · {{n}} reports",
                                    )
                                    .replace("{{first}}", &day(&c.first_on, false))
                                    .replace("{{median}}", &day(&c.median_on, false))
                                    .replace("{{n}}", &number(c.count));
                                view! {
                                    <li>
                                        <span class="medapp-text">{data::cycle_label(c.cycle_year)}</span>
                                        <span class="medapp-meta">{row}</span>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </div>
            }
        });
        Some(view! {
            <section aria-labelledby="medschools-arrivals-heading" class="medapp-section">
                <h2 id="medschools-arrivals-heading" class="medapp-h2">
                    {t.s("arrivals-heading", "When results arrive")}
                </h2>
                {by_day}
                {by_hour}
                {cycles}
            </section>
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_source_across_cycles() {
        let cycles = [vec!["CYCLETRACK", "ADMIT"], vec!["ADMIT"]];
        assert_eq!(overlay_source(&cycles, "CYCLETRACK"), Some("ADMIT"));
        assert_eq!(overlay_source(&cycles[..1], "ADMIT"), Some("ADMIT"));
        assert_eq!(overlay_source(&cycles[..1], "CYCLETRACK"), Some("CYCLETRACK"));
        assert_eq!(overlay_source(&[], "ADMIT"), None);
    }
}
