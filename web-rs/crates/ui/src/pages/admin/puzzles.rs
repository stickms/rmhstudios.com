//! /admin/daily-puzzles (`DailyPuzzlesAdmin.tsx`): a tab for each mode, a sheet for each day with the puzzle, its
//! answer and what players said was wrong.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use super::parts::{ask, hidden, hollow, send};
use crate::address::{Address, href};
use crate::i18n::use_t;

const MODES: [&str; 5] = ["alibi", "spectrum", "outcast", "chainlink", "impostor"];
const KINDS: [&str; 4] = ["two-answers", "wrong-answer", "unclear", "other"];

#[derive(Deserialize)]
struct Puzzles {
    days: Vec<PuzzleDay>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PuzzleDay {
    date_key: String,
    relation: String,
    puzzle: Option<Puzzle>,
    score_count: u64,
    replaceable: bool,
    generatable: bool,
    #[serde(default)]
    report_counts: std::collections::HashMap<String, u64>,
    #[serde(default)]
    reports: Vec<Report>,
    open_report_count: u64,
    review: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Puzzle {
    id: String,
    created_at: String,
    source: String,
    puzzle_text: String,
    answer_text: String,
}

#[derive(Deserialize)]
struct Report {
    handle: Option<String>,
    kind: String,
    note: Option<String>,
}

fn mode_of(address: &Address) -> &'static str {
    let asked = address.query("mode").unwrap_or_default();
    MODES.into_iter().find(|m| *m == asked).unwrap_or(MODES[0])
}

fn mode_title(mode: &str) -> &'static str {
    let t = use_t("daily-stats");
    match mode {
        "alibi" => t.s("mode-alibi", "Alibi"),
        "spectrum" => t.s("mode-spectrum", "Spectrum"),
        "outcast" => t.s("mode-outcast", "Outcast"),
        "chainlink" => t.s("mode-chainlink", "Chainlink"),
        _ => t.s("mode-impostor", "Impostor"),
    }
}

fn kind_said(kind: &str) -> &'static str {
    let t = use_t("puzzle-reports");
    match kind {
        "two-answers" => t.s("kind-two-answers", "Two answers fit"),
        "wrong-answer" => t.s("kind-wrong-answer", "The answer is wrong"),
        "unclear" => t.s("kind-unclear", "The clue is unclear or contradicts itself"),
        _ => t.s("kind-other", "Something else"),
    }
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([href("/api/admin/daily-puzzles", &[("mode", Some(mode_of(address)))])])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("puzzle-reports");
    let mode = mode_of(address);
    let tabs = desk::tabs(
        t.s("modes-label", "Puzzle modes"),
        "/admin/daily-puzzles",
        "mode",
        mode,
        MODES.map(|m| (m, mode_title(m).to_owned(), None)).to_vec(),
    );
    let body = match answers.found::<Puzzles>(1) {
        None => {
            view! { <p class="dk-empty" role="alert">{t.s("load-failed", "The puzzles did not load.")}</p> }.into_any()
        }
        Some(of) if of.days.is_empty() => hollow(t.s("empty-title", "No days to show"), "", None),
        Some(of) => of.days.into_iter().map(|d| day(d, mode)).collect_view().into_any(),
    };
    let frame = Frame::of("/admin/daily-puzzles").title(t.s("page-title", "Daily puzzles"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn day(d: PuzzleDay, mode: &'static str) -> impl IntoView + use<> {
    let t = use_t("puzzle-reports");
    let relation = match d.relation.as_str() {
        "future" => t.s("relation-future", "Coming"),
        "today" => t.s("relation-today", "Today"),
        _ => t.s("relation-past", "Past"),
    };
    let source = d.puzzle.as_ref().map_or_else(
        || t.s("no-puzzle", "Not generated yet"),
        |p| {
            if p.source == "deepseek" {
                t.s("source-model", "Written by the model")
            } else {
                t.s("source-fallback", "Built-in fallback")
            }
        },
    );
    let locked = if d.relation != "future" || d.score_count > 0 {
        t.s("locked-played", "Players have already played this puzzle")
    } else {
        t.s("locked-soon", "This day is about to start, so its puzzle cannot be replaced")
    };
    let scores = t.with("score-count", "{{n}} scores", &[("n", &desk::num(d.score_count))]).into_owned();
    let generate = d.generatable.then(|| {
        Act::post(t.s("generate", "Generate now"), "/api/admin/daily-puzzles/generate")
            .body(json!({ "gameMode": mode, "dateKey": d.date_key }))
            .done(t.s("generated", "The puzzle was generated."))
            .view()
    });
    let replace = match (&d.puzzle, d.replaceable) {
        (Some(p), true) => Some(
            Act::post(t.s("replace", "Replace"), "/api/admin/daily-puzzles/replace")
                .body(json!({ "gameMode": mode, "dateKey": d.date_key, "seenId": p.id, "seenCreatedAt": p.created_at }))
                .ask(
                    t.s("replace-title", "Replace this puzzle?"),
                    t.s(
                        "replace-description",
                        "A new puzzle is generated and takes its place for everyone. This can only be done before the day starts. The action is recorded in the audit log.",
                    ),
                )
                .done(t.s("replaced", "The puzzle was replaced."))
                .view(),
        ),
        (Some(_), false) => Some(view! { <span class="dk-note">{locked}</span> }.into_any()),
        (None, _) => None,
    };
    let words = d.puzzle.as_ref().map(|p| {
        view! {
            <div class="ad-pair">
                <div>
                    <h3>{t.s("puzzle-heading", "Puzzle")}</h3>
                    <p class="ad-pre" dir="auto">{p.puzzle_text.clone()}</p>
                </div>
                <div>
                    <h3>{t.s("answer-heading", "Answer")}</h3>
                    <p class="ad-pre" dir="auto">{p.answer_text.clone()}</p>
                </div>
            </div>
        }
    });
    let total: u64 = KINDS.iter().map(|k| d.report_counts.get(*k).copied().unwrap_or(0)).sum();
    let tally = KINDS
        .iter()
        .filter_map(|k| {
            let n = d.report_counts.get(*k).copied().unwrap_or(0);
            (n > 0).then(|| format!("{}: {}", kind_said(k), desk::num(n)))
        })
        .collect::<Vec<_>>()
        .join(" · ");
    let reports = if total == 0 {
        view! { <p class="dk-note">{t.s("no-reports", "No reports")}</p> }.into_any()
    } else {
        let rows = d
            .reports
            .into_iter()
            .map(|r| {
                let who = r.handle.map_or_else(|| t.s("no-handle", "No handle").to_owned(), |h| format!("@{h}"));
                view! {
                    <li>
                        <span class="dk-note"><bdi>{who}</bdi> " · " {kind_said(&r.kind)}</span>
                        {r.note.filter(|n| !n.is_empty()).map(|n| view! { <p class="ad-pre" dir="auto">{n}</p> })}
                    </li>
                }
            })
            .collect_view();
        view! { <p class="dk-note">{tally}</p> <ul class="ad-list">{rows}</ul> }.into_any()
    };
    let review = review_of(&d.date_key, mode, d.open_report_count, d.review.as_ref());
    view! {
        <section class="dk-sheet dk-section">
            <p class="dk-line">
                <b class="ad-figure"><bdi dir="ltr">{d.date_key.clone()}</bdi></b>
                {desk::badge(relation, Tone::Plain)}
                <span class="dk-note">{source} " · " {scores}</span>
            </p>
            {words}
            <div class="dk-rows__do">{generate}{replace}</div>
            {review}
            <h3>{t.s("reports-heading", "Reports")}</h3>
            {reports}
        </section>
    }
}

/// What was concluded about a day, and "Mark reviewed" while reports are open (`DayReview`).
fn review_of(date: &str, mode: &str, open: u64, review: Option<&Value>) -> Option<AnyView> {
    if open == 0 && review.is_none() {
        return None;
    }
    let t = use_t("fix-notices");
    let state = review.map(|r| {
        let mut said = if r["outcome"] == "fault" {
            t.s("review-state-fault", "Reviewed: the puzzle had a fault").to_owned()
        } else {
            t.s("review-state-stands", "Reviewed: the answer stands").to_owned()
        };
        if open > 0 {
            said.push_str(" · ");
            said.push_str(&t.with("review-open-count", "{{n}} still open", &[("n", &desk::num(open))]));
        }
        view! { <span class="dk-note">{said}</span> }
    });
    let button = (open > 0).then(|| {
        let outcomes = [
            ("fault", t.s("outcome-fault", "You were right: the puzzle had a fault. Thank you.")),
            ("stands", t.s("outcome-stands", "We checked the puzzle and its answer stands.")),
        ]
        .into_iter()
        .map(|(value, said)| {
            view! {
                <label class="dk-check">
                    <input type="radio" name="outcome" value=value checked={value == "stands"} />
                    <span>{said}</span>
                </label>
            }
        })
        .collect_view();
        ask(
            t.s("review-open", "Mark reviewed"),
            false,
            view! {
                <form
                    class="dk-form"
                    data-send="POST"
                    data-to="/api/admin/daily-puzzles/review"
                    data-said=t.s("review-done", "The reports were marked reviewed.")
                >
                    <p><b>{t.s("review-title", "Mark these reports reviewed")}</b></p>
                    <p class="dk-note">
                        {t.s(
                            "review-description",
                            "Each member with an open report on this day is told the outcome once. The puzzle and the scores do not change. The action is recorded in the audit log.",
                        )}
                    </p>
                    {hidden("gameMode", mode.to_owned())}
                    {hidden("dateKey", date.to_owned())}
                    <fieldset>
                        <legend class="sr-only">{t.s("review-outcome-legend", "Outcome")}</legend>
                        {outcomes}
                    </fieldset>
                    <label class="dk-field">
                        <span>{t.s("review-note-label", "Note to the reporters (optional)")}</span>
                        <small class="dk-note">
                            {t.s("review-note-hint", "Each reporter is shown this note, as plain text, with the outcome.")}
                        </small>
                        <textarea
                            name="note"
                            rows="3"
                            maxlength="300"
                            dir="auto"
                            placeholder=t
                                .s("review-note-placeholder", "Reporters have played this puzzle. Add a note (optional)")
                        ></textarea>
                    </label>
                    {send(t.s("review-submit", "Mark reviewed"), false)}
                </form>
            },
        )
    });
    Some(view! { <div class="dk-line">{state}{button}</div> }.into_any())
}
