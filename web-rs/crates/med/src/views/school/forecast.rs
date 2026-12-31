//! The Forecast tab (`ForecastTab.tsx`) and, under it, the member's own estimate (`SchoolChances.tsx`,
//! `tracker/ChanceLine.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::href;
use site_ui::i18n::use_t;

use super::State;
use super::charts::{self, Zoom};
use super::controls::{self, CHARTED};
use super::data::{self, Detail, Forecast, day, number};
use crate::query::use_query;
use crate::ui::{MedEmpty, labels};

pub fn view(state: State, detail: Detail) -> AnyView {
    let t = use_t("medschools");
    let slug = state.slug;
    // "All programs" is not a forecast of its own: it reads the regular program.
    let program = Memo::new(move |_| if state.program.get() == "PHD" { "PHD" } else { "REG" });
    let kind = Memo::new(move |_| state.search.with(|s| s.kind));
    let source = state.source;
    let query = use_query::<Forecast>(move || {
        Some(data::forecast_path(&slug.get_value(), program.get(), kind.get(), source.param()))
    });
    let zoom: Zoom = RwSignal::new(None);
    let choices = move || {
        view! {
            {state.program_control()}
            {controls::option_group(
                "med-forecast-type",
                t.s("school-type-label", "Category"),
                kind.get(),
                CHARTED.iter().map(|k| ((*k).to_owned(), labels::event(k))).collect(),
                Callback::new(move |next: String| state.set_kind(&next)),
            )}
        }
    };
    let degree = detail.school.degree.clone();
    let body = move || {
        if query.error.get().is_some() {
            return view! {
                <MedEmpty
                    title=t.s("forecast-load-failed", "Could not load the forecast.")
                    on_retry=Callback::new(move |()| query.refetch())
                />
            }
            .into_any();
        }
        let Some(data) = query.data.get() else {
            return controls::loading(t.s("loading", "Loading…"), controls::chart_skeleton());
        };
        content(state, &degree, program.get(), kind.get(), &data, zoom)
    };
    view! {
        <div class="medapp-tab">
            <div class="flex flex-wrap gap-x-6 gap-y-3">{choices}</div>
            <div
                class=move || if query.stale.get() { "medapp-swap medapp-stale" } else { "medapp-swap" }
                aria-busy=move || query.stale.get().then_some("true")
            >
                {body}
            </div>
        </div>
    }
    .into_any()
}

/// A line of words under the chart.
fn meta(text: impl Into<String>) -> AnyView {
    let text = text.into();
    view! { <p class="medapp-meta">{text}</p> }.into_any()
}

fn content(state: State, degree: &str, program: &str, kind: &str, data: &Forecast, zoom: Zoom) -> AnyView {
    let t = use_t("medschools");
    let preferred = state.source.primary();
    let program_word = labels::program(program, Some(degree));
    let all = (state.program.get_untracked() == "ALL").then(|| {
        meta(
            t.s("forecast-program-note", "A forecast is made for one program at a time. Showing {{program}}.")
                .replace("{{program}}", program_word),
        )
    });
    let admit_phd = (data.source.as_deref() == Some("ADMIT") && program == "PHD").then(|| {
        meta(
            t.s(
                "forecast-admit-phd-note",
                "Admit.org only began reporting {{program}} separately this cycle, so this forecast is not accurate for {{program}}.",
            )
            .replace("{{program}}", program_word),
        )
    });
    let drawn = data.status != "no-data";
    let other = data.source.as_deref().filter(|s| drawn && *s != preferred).map(|source| {
        meta(
            t.s(
                "source-forecast-other",
                "This forecast is made from {{source}}, the school’s primary source. There is none from {{chosen}}.",
            )
            .replace("{{source}}", labels::source(source))
            .replace("{{chosen}}", labels::source(preferred)),
        )
    });
    let chart = if drawn {
        let title = t.s("forecast-title", "{{type}}, forecast").replace("{{type}}", labels::event(kind));
        charts::forecast_band(title, kind, data, zoom)
    } else {
        view! { <MedEmpty title=t.s("forecast-empty-no-data", "No reported events yet this cycle.") /> }.into_any()
    };
    let history = (data.status == "no-history").then(|| {
        meta(t.s("forecast-empty-no-history", "Earlier cycles do not have enough reported events for a forecast."))
    });
    let pending =
        (data.status == "pending").then(|| meta(t.s("forecast-empty-pending", "The forecast is computed once a day.")));
    let summary = data.summary.as_ref().map(|s| {
        // A range that prints as one value reads "about 27", never "between 27 and 27".
        let [p10, p50, p90] = [s.total.p10, s.total.p50, s.total.p90].map(number);
        let total = if p10 == p90 {
            t.s("forecast-total-point", "{{type}}: expected total about {{p50}}")
        } else {
            t.s("forecast-total", "{{type}}: expected total {{p50}}, likely between {{p10}} and {{p90}}")
        };
        let total = total
            .replace("{{type}}", labels::event(kind))
            .replace("{{p50}}", &p50)
            .replace("{{p10}}", &p10)
            .replace("{{p90}}", &p90);
        let [from, half, to] = [&s.half_on.p10, &s.half_on.p50, &s.half_on.p90].map(|d| day(d, false));
        let line = if from == to {
            t.s("forecast-half-point", "Half of them around {{date}}")
        } else {
            t.s("forecast-half", "Half of them by {{date}}, likely between {{from}} and {{to}}")
        };
        let line = line.replace("{{date}}", &half).replace("{{from}}", &from).replace("{{to}}", &to);
        view! {
            <ul class="medapp-list medapp-panel">
                <li class="medapp-text">{total}</li>
                <li class="medapp-text">{line}</li>
            </ul>
        }
    });
    let as_of = data
        .as_of
        .as_ref()
        .filter(|_| data.status == "ready" || data.status == "early")
        .map(|d| meta(t.s("forecast-asof", "Forecast as of {{date}}.").replace("{{date}}", &day(d, false))));
    let mut names: Vec<&str> = Vec::new();
    for basis in &data.basis {
        let name = labels::source(&basis.source);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let names = names.join(", ");
    let basis = match data.basis.len() {
        0 => None,
        1 => Some(meta(
            t.s("forecast-basis-one", "Based on one earlier cycle from {{source}}.").replace("{{source}}", &names),
        )),
        n => Some(meta(
            t.s("forecast-basis", "Based on {{n}} earlier cycles from {{source}}.")
                .replace("{{n}}", &number(n as f64))
                .replace("{{source}}", &names),
        )),
    };
    let narrow = (data.basis.len() == 1).then(|| {
        meta(t.s("forecast-basis-narrow", "With one earlier cycle the range is narrower than the real uncertainty."))
    });
    let early =
        (data.status == "early").then(|| {
            meta(t.s(
                "forecast-early",
                "Early in the cycle, so the range is wide and rests on the totals of earlier cycles.",
            ))
        });
    let estimated = data.day_zero_estimated.then(|| {
        meta(
            t.s("school-day-zero-estimated", "Cycle start estimated as {{date}}.")
                .replace("{{date}}", &day(&data.day_zero_on, false)),
        )
    });
    view! {
        <div class="medapp-section">
            <h2 class="medapp-h2">
                {t.s("forecast-heading", "{{cycle}} cycle").replace("{{cycle}}", &data::cycle_label(data.cycle_year))}
            </h2>
            {all}
            {admit_phd}
            {other}
            {chart}
            {history}
            {pending}
            {summary}
            <div class="medapp-stack">{as_of} {basis} {narrow} {early} {estimated}</div>
            <SchoolChances state=state cycle=data.cycle_year />
        </div>
    }
    .into_any()
}

/* ------------------------- the member's own estimate ------------------------- */

#[derive(Deserialize)]
struct ChancePoint {
    on: String,
    percent: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chance {
    program: String,
    status: String,
    complete_from: Option<String>,
    invited_on: Option<String>,
    as_of: Option<String>,
    basis: Option<f64>,
    #[serde(default)]
    points: Vec<ChancePoint>,
}

#[derive(Deserialize)]
struct Chances {
    chances: Vec<Chance>,
}

/// The lines of one application: the lead over the horizons, the horizons, and the lines under them.
fn chance_line(chance: &Chance) -> Option<AnyView> {
    let t = use_t("medschools");
    let mut lead = None;
    let mut horizons = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    // Numbers and dates sit in first-strong isolates so a right-to-left sentence keeps their order.
    let isolated = |v: String| format!("\u{2068}{v}\u{2069}");
    match chance.status.as_str() {
        "estimate" => {
            lead = Some(t.s("chance-lead", "If you have not heard by today, the chance of an interview invite:"));
            horizons = chance
                .points
                .iter()
                .map(|p| {
                    t.s("chance-horizon", "by {{date}} · {{percent}}")
                        .replace("{{date}}", &isolated(day(&p.on, false)))
                        .replace("{{percent}}", &isolated(format!("{}%", number(p.percent))))
                })
                .collect();
            if let (Some(as_of), Some(basis)) = (&chance.as_of, chance.basis) {
                lines.push(
                    t.s("chance-basis", "Estimate as of {{date}}, from at least {{n}} members' applications at this school.")
                        .replace("{{date}}", &day(as_of, false))
                        .replace("{{n}}", &number(basis)),
                );
            }
        }
        "thin" => lines.push(
            t.s("chance-thin", "Not enough data yet for an estimate here. It needs at least 20 members at this school.")
                .to_owned(),
        ),
        "no-complete" => lines.push(
            t.s(
                "chance-no-complete-or-secondary",
                "Add the date your application was complete, or the date you submitted the secondary, to see an estimate.",
            )
            .to_owned(),
        ),
        "not-complete-yet" => lines.push(
            if chance.complete_from.as_deref() == Some("secondary-submitted") {
                t.s(
                    "chance-not-complete-yet-secondary",
                    "The secondary submitted date is still ahead. The estimate starts once it has passed.",
                )
            } else {
                t.s("chance-not-complete-yet", "The complete date is still ahead. The estimate starts once it has passed.")
            }
            .to_owned(),
        ),
        "invited" => {
            let on = chance.invited_on.as_deref().map(|d| day(d, false)).unwrap_or_default();
            lines.push(t.s("chance-invited", "Invited on {{date}}.").replace("{{date}}", &on));
        }
        "beyond" => lines.push(
            t.s("chance-beyond", "Too few comparable applications are still waiting at this point for an estimate.")
                .to_owned(),
        ),
        _ => {}
    }
    if lines.is_empty() && horizons.is_empty() {
        return None;
    }
    Some(
        view! {
            <div class="medapp-aside" data-chance=chance.status.clone()>
                {lead.map(|lead| view! { <p class="medapp-meta">{lead}</p> })}
                {(!horizons.is_empty())
                    .then(|| {
                        view! {
                            <ul class="medapp-horizons">
                                {horizons.into_iter().map(|h| view! { <li>{h}</li> }).collect_view()}
                            </ul>
                        }
                    })}
                {lines.into_iter().map(|line| view! { <p class="medapp-meta">{line}</p> }).collect_view()}
            </div>
        }
        .into_any(),
    )
}

/// Asked only of a signed-in member, and nothing when there is nothing to say: an addition, never a gate.
#[component]
fn SchoolChances(state: State, cycle: i64) -> impl IntoView {
    let signed_in = state.med.signed_in();
    let slug = state.slug.get_value();
    let query = use_query::<Chances>(move || {
        signed_in.then(|| {
            let cycle = cycle.to_string();
            href("/api/medschools/me/chances", &[("school", Some(&slug)), ("cycle", Some(&cycle))])
        })
    });
    move || {
        let data = query.data.get()?;
        let shown: Vec<&Chance> = data.chances.iter().filter(|c| c.status != "closed").collect();
        if !signed_in || shown.is_empty() {
            return None;
        }
        let title = use_t("medschools").s("chance-heading", "Your estimate");
        let many = shown.len() > 1;
        Some(view! {
            <section class="medapp-section medapp-section--panel" aria-label=title>
                <h2 class="medapp-h2">{title}</h2>
                {shown
                    .into_iter()
                    .map(|c| {
                        view! {
                            <div>
                                {many.then(|| view! { <p class="medapp-label">{labels::program(&c.program, None)}</p> })}
                                {chance_line(c)}
                            </div>
                        }
                    })
                    .collect_view()}
            </section>
        })
    }
}
