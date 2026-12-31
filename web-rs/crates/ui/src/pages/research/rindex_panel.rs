//! A researcher's r-index, on their sheet (`RIndexPanel.tsx`): not measured, measuring, waiting, measured or failed.
//! The script starts a measurement and, while one runs, takes this panel again from the server (`/api/rs/research-rindex`).

use leptos::prelude::*;
use serde::Deserialize;

use super::types::FieldRef;
use super::{fields, kit, words};
use crate::address::{Address, href};
use crate::calc::research::{fields as field_table, paper_href, rindex::CARRIED_WEIGHT};
use crate::dates::{Day, Moment};
use crate::i18n::T;
use crate::pages::{Answers, Drawn, drawn};

/// The longest course of values drawn.
const COURSE_ROWS: usize = 25;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Progress {
    done: i64,
    total: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Paper {
    id: String,
    title: String,
    score: i64,
    carried: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Totals {
    raw: i64,
    live: i64,
    carried: i64,
}

#[derive(Deserialize)]
pub struct Reach {
    field: FieldRef,
    count: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    pub status: String,
    progress: Progress,
    pub r: i64,
    h: Option<i64>,
    core: Vec<Paper>,
    totals: Totals,
    reach: Vec<Reach>,
    computed_at: Option<String>,
    waiting_until: Option<String>,
    error_code: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Answer {
    pub state: Option<State>,
}

/// Papers ranked by score, each a bar on one scale, with a line where the score meets the rank.
fn scores(t: T, state: &State) -> AnyView {
    let rows: Vec<&Paper> = state.core.iter().take(COURSE_ROWS).collect();
    let r = state.r;
    let max = rows.iter().map(|x| x.score).max().unwrap_or(0).max(1);
    let title_of =
        |x: &Paper| if x.title.is_empty() { t.s("rr-untitled", "Untitled").to_owned() } else { x.title.clone() };
    let items = rows
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let rank = i as i64 + 1;
            let said = t
                .with(
                    "rr-rx-cv-row",
                    "score {{score}}, live {{live}}, carried {{carried}}",
                    &[
                        ("score", &kit::fig(x.score)),
                        ("live", &kit::fig((x.score - x.carried).max(0))),
                        ("carried", &kit::fig(x.carried)),
                    ],
                )
                .into_owned();
            let title = title_of(x);
            let to = paper_href(&x.id, None);
            view! {
                <li data-cut=(rank == r).then_some("")>
                    <span class="pp-ri-rank">{kit::fig(rank)}</span>
                    <a class="pp-ri-title" href=to dir="auto" title=x.title.clone()>{title}</a>
                    <span class="pp-ri-bar" aria-hidden="true">
                        <span class="pp-bar" style=format!("--v:{}", x.score as f64 / max as f64)></span>
                    </span>
                    <span class="pp-ri-n">
                        <span aria-hidden="true">{kit::fig(x.score)}</span>
                        <span class="pp-vh">{said}</span>
                    </span>
                </li>
            }
        })
        .collect_view();
    let lede = if rows.len() as i64 > r {
        t.with("rr-rx-cv-lede", "Papers ranked by score. The rank line crosses the scores at {{r}}. Paper {{r}} scores at least {{r}}, paper {{next}} does not.", &[("r", &kit::fig(r)), ("next", &kit::fig(r + 1))])
    } else {
        t.with(
            "rr-rx-cv-lede-all",
            "Papers ranked by score. Paper {{r}} scores at least {{r}}.",
            &[("r", &kit::fig(r))],
        )
    };
    let source =
        t.with("pp-ri-score-src", "{{n}} papers measured. OpenAlex.", &[("n", &kit::fig(state.progress.done))]);
    let caption = [&*lede, " ", &*source].concat();
    let columns = [
        t.s("pp-ri-col-rank", "Rank"),
        t.s("pp-ri-col-paper", "Paper"),
        t.s("rr-rx-key-live", "live citations"),
        t.s("rr-rx-key-carried", "carried into other fields"),
        t.s("pp-ri-col-score", "Score"),
    ];
    let cells = rows
        .iter()
        .enumerate()
        .map(|(i, x)| {
            vec![
                kit::fig(i as i64 + 1).into_any(),
                view! { <bdi dir="auto">{title_of(x)}</bdi> }.into_any(),
                kit::fig((x.score - x.carried).max(0)).into_any(),
                kit::fig(x.carried).into_any(),
                kit::fig(x.score).into_any(),
            ]
        })
        .collect();
    let table =
        kit::table(t.s("pp-ri-score-title", "Papers by score"), &columns, &[true, false, true, true, true], cells);
    view! {
        <figure class="pp-ri-fig">
            <ol class="pp-ri-score" aria-label=t.s("pp-ri-score-title", "Papers by score")>{items}</ol>
            <figcaption class="pp-bars-caption">{caption}</figcaption>
            <div>
                <button type="button" class="pp-act" aria-expanded="false" aria-controls="pp-ri-table" data-rr-as-table="" data-figure=t.s("pp-as-figure", "As a figure")>
                    {t.s("pp-as-table", "As a table")}
                </button>
            </div>
            <div id="pp-ri-table" class="pp-vh">{table}</div>
        </figure>
    }
    .into_any()
}

/// The three figures of a measured r-index.
fn figures(t: T, state: &State) -> AnyView {
    let aside = (state.totals.raw - state.totals.live).max(0);
    let unit = t.s("rr-unit-citations", "citations");
    let sieve = vec![
        (t.s("rr-rx-sieve-aside-sr", "set aside").to_owned(), aside, None),
        (t.s("rr-rx-sieve-live", "live, counted once").to_owned(), state.totals.live, None),
        (t.s("rr-rx-key-carried", "carried into other fields").to_owned(), state.totals.carried, None),
    ];
    let sieve_caption = t
        .with(
            "pp-ri-sieve-caption", "All {{raw}} citations of the {{n}} papers measured. Set aside are citations by the paper’s own authors and by work nobody built on. A carried citation counts {{w}} times. OpenAlex.",
            &[("raw", &kit::fig(state.totals.raw)), ("n", &kit::fig(state.progress.done)), ("w", &kit::fig(CARRIED_WEIGHT))],
        )
        .into_owned();
    let total: i64 = state.reach.iter().map(|x| x.count).sum();
    let reach = (!state.reach.is_empty() && total > 0).then(|| {
        let all = t.s("rr-rx-reach-all", "All live citations");
        let values = state
            .reach
            .iter()
            .take(12)
            .map(|x| {
                let link = field_table::slug_of(x.field.id).map(field_table::href);
                (kit::field_name(t, x.field.id, &x.field.name), x.count, link)
            })
            .collect();
        let figure = kit::bars(
            false,
            vec![kit::Series { name: all.to_owned(), values }],
            all,
            t.s("rr-rx-reach-lede", "Live citations by the citing work’s field."),
            "pp-ri-reach",
            Some(t.s("pp-ri-col-field", "Citing field")),
        );
        view! { <div><h3 class="pp-ri-h">{t.s("rr-rx-reach-title", "Where its citations come from")}</h3>{figure}</div> }
    });
    let scores = (!state.core.is_empty())
        .then(|| view! { <div><h3 class="pp-ri-h">{t.s("pp-ri-score-title", "Papers by score")}</h3>{scores(t, state)}</div> });
    let sieve = kit::bars(
        false,
        vec![kit::Series { name: unit.to_owned(), values: sieve }],
        unit,
        &sieve_caption,
        "pp-ri-sieve",
        Some(t.s("pp-ri-col-kind", "Kind")),
    );
    view! {
        <div class="pp-ri-figs">
            {scores}
            <div><h3 class="pp-ri-h">{t.s("rr-rx-sieve-title", "Which citations count")}</h3>{sieve}</div>
            {reach}
        </div>
    }
    .into_any()
}

pub fn panel(t: T, id: &str, name: &str, state: Option<State>) -> AnyView {
    let phase = match &state {
        None => "none",
        Some(s) if s.status == "failed" => "failed",
        Some(s) if s.status == "done" => "done",
        Some(s) if s.waiting_until.is_some() => "waiting",
        Some(_) => "moving",
    };
    let r = kit::fig(state.as_ref().map_or(0, |s| s.r));
    let said = match phase {
        "done" => t.with("rr-rp-says-done", "The r-index of {{name}} is {{r}}.", &[("name", &name), ("r", &r)]),
        "moving" => t.with(
            "rr-rp-says-moving",
            "The r-index of {{name}} is at least {{r}} so far.",
            &[("name", &name), ("r", &r)],
        ),
        "waiting" => {
            t.with("rr-rp-says-waiting", "The r-index of {{name}} is waiting to be measured.", &[("name", &name)])
        }
        "failed" => t.with("rr-rp-says-failed", "The r-index of {{name}} could not be measured.", &[("name", &name)]),
        _ => t.with("rr-rp-says-none", "The r-index of {{name}} is not yet measured.", &[("name", &name)]),
    }
    .into_owned();
    let measure = |primary: bool, label: &'static str| {
        view! {
            <button type="button" class="pp-act" data-primary=primary.then_some("") data-rr-measure="" data-starting=t.s("rr-ri-starting", "Starting")>
                {label}
            </button>
        }
    };
    let failed_text = || match state.as_ref().and_then(|s| s.error_code.as_deref()) {
        Some("source") => t.s("rr-ri-err-source", "OpenAlex stopped answering. Start it again in a few minutes."),
        Some("timeout") => t.s("rr-ri-err-timeout", "The measurement took too long and stopped. Start it again."),
        Some("allowance") => t.s("rr-ri-err-allowance", "The day’s allowance ran out twice. Start it again tomorrow."),
        _ => t.s("rr-ri-failed", "The last measurement did not finish. Start it again."),
    };
    let body = match (phase, &state) {
        ("done", Some(s)) => {
            let when = s.computed_at.as_deref().and_then(Moment::read).map(|m| {
                t.with("rr-ri-when", "Measured {{date}} from OpenAlex.", &[("date", &m.day(Day::Medium))]).into_owned()
            });
            view! {
                <p class="pp-ri-value" aria-hidden="true">
                    <span class="pp-figure-n">{kit::fig(s.r)}</span>
                    {s.h.map(|h| view! { <span class="pp-data pp-ri-h-index">{["h ", &kit::fig(h)].concat()}</span> })}
                </p>
                <p class="pp-note">{when}</p>
                <p>{measure(false, t.s("pp-ri-again", "Measure again"))}</p>
                <p class="pp-note" role="alert" data-rr-ri-error="" hidden></p>
                {figures(t, s)}
            }
            .into_any()
        }
        ("waiting", Some(s)) => {
            let sentence = t.with(
                "rr-ri-waiting",
                "Waiting for the next OpenAlex allowance. It starts after {{time}}.",
                &[("time", &"\u{e000}")],
            );
            view! { <p class="pp-ri-waiting" role="status">{fields::timed(&sentence, s.waiting_until.as_deref())}</p> }
                .into_any()
        }
        ("moving", Some(s)) => {
            let total = s.progress.total;
            let done = if total > 0 { s.progress.done.min(total) } else { s.progress.done };
            let read = t
                .with(
                    "pp-ri-measuring",
                    "Measuring. {{done}} of {{total}} papers read.",
                    &[("done", &kit::fig(done)), ("total", &kit::fig(total))],
                )
                .into_owned();
            let ratio = if total > 0 { (done as f64 / total as f64).min(1.0) } else { 0.0 };
            let line = if s.status == "queued" {
                t.s("rr-ri-queued", "Queued. It starts in a moment.").to_owned()
            } else {
                read.clone()
            };
            view! {
                <div class="pp-ri-progress">
                    <p class="pp-ri-value" aria-hidden="true">
                        <span class="pp-data">{t.s("rr-rp-at-least", "at least")}</span>" "<span class="pp-figure-n">{kit::fig(s.r)}</span>
                    </p>
                    <div
                        class="pp-ri-track"
                        role="progressbar"
                        aria-valuemin="0"
                        aria-valuemax=total.max(done)
                        aria-valuenow=done
                        aria-valuetext=read
                        aria-label=t.s("rr-ri-progress", "Measuring")
                    >
                        <span class="pp-ri-fill" style=format!("--v:{ratio}")></span>
                    </div>
                    <p class="pp-note">{line}</p>
                </div>
            }
            .into_any()
        }
        _ => {
            let failed = phase == "failed";
            let lead = if failed {
                view! {
                    <div role="alert">
                        {kit::notice(Some(t.s("rr-rp-failed-word", "not measured")), true, view! { <p>{failed_text()}</p> })}
                    </div>
                }
                .into_any()
            } else {
                view! {
                    <p class="pp-ri-none">{t.s("pp-ri-none", "Not measured yet.")}</p>
                    <p class="pp-note">{t.s("rr-ri-start-body-2", "Counts each paper’s citing papers in OpenAlex, sets aside authors citing themselves and citations nobody built on, and counts the rest. Most researchers take a few minutes. The most cited can take half an hour.")}</p>
                }
                .into_any()
            };
            let label = if failed { t.s("rr-retry", "Try again") } else { t.s("rr-rp-measure", "Measure") };
            view! {
                {lead}
                <p>{measure(true, label)}</p>
                <p class="pp-note" role="alert" data-rr-ri-error="" hidden></p>
            }
            .into_any()
        }
    };
    view! {
        <div
            class="pp-ri"
            aria-busy=(phase == "moving").then_some("true")
            data-phase=phase
            data-rr-ri=id.to_owned()
            data-busy=t.s("rr-ri-busy", "Many measurements are running. Try again in a few minutes.")
            data-error=t.s("rr-ri-start-error", "The measurement could not start. Try again.")
        >
            <p class="pp-vh" role="status">{said}</p>
            {body}
        </div>
    }
    .into_any()
}

pub fn part_asks(address: &Address) -> Vec<String> {
    let id = address.query("id");
    vec![href("/api/research/r-index", &[("id", id)]), href("/api/research/researcher", &[("id", id)])]
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let state = answers.found::<Answer>(0)?.state;
    let name = answers.found::<super::researcher::Found>(1).map(|f| f.researcher.name).unwrap_or_default();
    drawn(panel(words(), address.query("id").unwrap_or_default(), &name, state))
}
