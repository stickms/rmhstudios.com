//! The census (`CensusPanel.tsx`): answering it, its published results, and a moderator's controls.

use leptos::prelude::*;
use serde::Deserialize;

use super::{button, timed};
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::ui::EmptyState;
use crate::ui::button::{Size, Variant};

use super::super::Answers;
use super::super::community::Ctx;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Census {
    id: String,
    title: String,
    description: Option<String>,
    closes_at: Option<String>,
    closed: bool,
    response_count: usize,
    answered: bool,
    questions: Option<Vec<Question>>,
    results: Option<Vec<Result_>>,
    min_responses: usize,
    withheld: bool,
}

#[derive(Deserialize)]
struct Question {
    id: String,
    prompt: String,
    kind: String,
    options: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    id: String,
    label: String,
}

#[derive(Deserialize)]
struct Result_ {
    prompt: String,
    options: Vec<Tally>,
}

#[derive(Deserialize)]
struct Tally {
    label: String,
    count: usize,
    pct: usize,
}

#[derive(Deserialize)]
struct Answered {
    census: Option<Census>,
}

pub fn draw(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    let t = use_t("f-communities-plus");
    let answered: Answered = answers.found(4)?;
    let moderates = ctx.moderates();
    let Some(census) = answered.census else {
        return Some(match moderates {
            true => create(t).into_any(),
            false => view! {
                <EmptyState
                    title=t.s("census-none", "No census yet").to_owned()
                    description=t
                        .s("census-none-desc", "When the mods run a community survey, it appears here.")
                        .to_owned()
                />
            }
            .into_any(),
        });
    };
    let n = census.response_count;
    let responses = t
        .count("census-responses", "{{n}} response so far", "{{n}} responses so far", n)
        .replace("{{n}}", &n.to_string());
    let closes = census
        .closes_at
        .as_deref()
        .filter(|at| !census.closed && Moment::read(at).is_some())
        .map(|at| timed(t.s("census-closes-at", "closes {{date}}"), &[("date", at, "date")], None));
    let id = census.id.clone();
    let form = census.questions.map(|questions| match ctx.joined {
        true => answer(t, &id, questions).into_any(),
        false => view! { <p class="ct-quiet">{t.s("census-join", "Join the community to answer.")}</p> }.into_any(),
    });
    let min = census.min_responses;
    let results = census.results.map(|results| {
        results
            .into_iter()
            .map(|q| {
                let rows = q
                    .options
                    .into_iter()
                    .map(|o| {
                        let pct = o.pct.to_string();
                        let said = [o.label.as_str(), ": ", &pct, "%"].concat();
                        view! {
                            <li>
                                <div class="ct-tally">
                                    <bdi>{o.label}</bdi>
                                    <span class="t-meta">{pct.clone()} "% (" {o.count} ")"</span>
                                </div>
                                <div class="ct-bar" role="img" aria-label=said>
                                    <span style=["width:", &pct, "%"].concat()></span>
                                </div>
                            </li>
                        }
                    })
                    .collect_view();
                view! {
                    <section class="ct-card">
                        <h4 class="t-heading" dir="auto">{q.prompt}</h4>
                        <ul>{rows}</ul>
                    </section>
                }
            })
            .collect_view()
    });
    let again = (moderates && census.closed).then(|| {
        view! {
            <div class="ct-end">{button(Variant::Default, "census-new", t.s("census-new", "Open a new census"))}</div>
            <div id="census-create" data-fold hidden>
                {create(t)}
            </div>
        }
    });
    Some(
        view! {
            <section class="ct-card" data-census=id.clone()>
                <h3 class="ct-title" dir="auto">{census.title}</h3>
                {census
                    .description
                    .filter(|d| !d.is_empty())
                    .map(|d| view! { <p class="ct-body ct-quiet" dir="auto">{d}</p> })}
                <p class="t-meta">{responses} {closes.map(|closes| view! { " · " {closes} })}</p>
                {(moderates && !census.closed)
                    .then(|| {
                        view! {
                            <div class="ct-acts">
                                {button(
                                    Variant::Default,
                                    "census-close",
                                    t.s("census-close", "Close and publish results"),
                                )}
                            </div>
                        }
                    })}
            </section>
            {form}
            {(!census.closed && census.answered)
                .then(|| {
                    view! {
                        <p class="ct-note">
                            {t
                                .s(
                                    "census-thanks",
                                    "Thanks for answering. Results are published when the census closes.",
                                )}
                        </p>
                    }
                })}
            {census
                .withheld
                .then(|| {
                    let words = t
                        .count(
                            "census-withheld",
                            "This census closed with fewer than {{n}} response, so results are not published to protect privacy.",
                            "This census closed with fewer than {{n}} responses, so results are not published to protect privacy.",
                            min,
                        )
                        .replace("{{n}}", &min.to_string());
                    view! { <p class="ct-card ct-quiet">{words}</p> }
                })}
            {results}
            {again}
        }
        .into_any(),
    )
}

fn answer(t: T, census: &str, questions: Vec<Question>) -> impl IntoView {
    let fields = questions
        .into_iter()
        .map(|q| {
            let kind = if q.kind == "multi" { "checkbox" } else { "radio" };
            let name = ["census-", &q.id].concat();
            let options = q
                .options
                .into_iter()
                .map(|o| {
                    view! {
                        <label class="ct-choice">
                            <input type=kind name=name.clone() value=o.id />
                            <bdi>{o.label}</bdi>
                        </label>
                    }
                })
                .collect_view();
            view! {
                <fieldset data-question=q.id>
                    <legend class="t-heading" dir="auto">{q.prompt}</legend>
                    {options}
                </fieldset>
            }
        })
        .collect_view();
    view! {
        <form class="ct-card ct-form" data-form="census-answer" data-census=census.to_owned()>
            {fields}
            <p class="t-meta">
                {t.s("census-privacy", "Answers are anonymous: only totals are ever stored or shown, never who chose what.")}
            </p>
            <div class="ct-end">{submit(t.s("census-submit", "Submit answers"), true)}</div>
        </form>
    }
}

/// The form's own button. It waits, disabled, until the browser has seen that the form is filled.
pub(super) fn submit(label: &'static str, waits: bool) -> impl IntoView {
    view! {
        <button
            type="submit"
            data-slot="button"
            data-variant="default"
            data-size="sm"
            class=Variant::Default.class(Size::Sm)
            disabled=waits
        >
            {label}
        </button>
    }
}

/// One question of a new census. The browser numbers them and copies the first for another.
fn question(t: T) -> impl IntoView {
    let prompt = t.s("census-question-ph", "Question {{n}}").replace("{{n}}", "1");
    let options = t.s("census-options-ph", "One option per line (2 to 8)");
    view! {
        <fieldset class="ct-draft" data-draft data-line=t.s("census-question-ph", "Question {{n}}")>
            <div class="ct-row">
                <input
                    class="ct-input"
                    name="prompt"
                    dir="auto"
                    maxlength="140"
                    placeholder=prompt.clone()
                    aria-label=prompt
                    required
                />
                <select class="ct-input ct-kind" name="kind" aria-label=t.s("census-kind", "Answer type")>
                    <option value="single">{t.s("census-kind-single", "Pick one")}</option>
                    <option value="multi">{t.s("census-kind-multi", "Pick several")}</option>
                </select>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    data-size="icon-sm"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-act="question-remove"
                    aria-label=t.s("census-remove-question", "Remove question")
                    hidden
                >
                    {icon(Icon::Trash2, "h-4 w-4")}
                </button>
            </div>
            <textarea class="ct-input" name="options" dir="auto" rows="3" placeholder=options aria-label=options></textarea>
        </fieldset>
    }
}

fn create(t: T) -> impl IntoView {
    let title = t.s("census-title-ph", "Census title");
    let about = t.s("census-desc-ph", "What is this survey for? (optional)");
    view! {
        <form class="ct-card ct-form" data-form="census-create">
            <h3 class="t-heading">{t.s("census-create-title", "Open a community census")}</h3>
            <input class="ct-input" name="title" dir="auto" maxlength="100" placeholder=title aria-label=title required />
            <textarea class="ct-input" name="description" dir="auto" maxlength="500" placeholder=about aria-label=about></textarea>
            <label class="ct-label">
                {t.s("census-closes", "Closes automatically (optional)")}
                <input class="ct-input" type="datetime-local" name="closesAt" />
            </label>
            {question(t)}
            <div class="ct-between">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="sm"
                    class=Variant::Default.class(Size::Sm)
                    data-act="question-add"
                >
                    {icon(Icon::Plus, "h-4 w-4")}
                    " "
                    {t.s("census-add-question", "Add question")}
                </button>
                {submit(t.s("census-create", "Open census"), true)}
            </div>
        </form>
    }
}
