//! /admin/media-sweep (`MediaSweepPanel.tsx`): the uploads and clips nobody uses. Preview what a run would delete, run
//! it, and see the last runs.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::Address;
use crate::i18n::use_t;
use crate::link::localized;

#[derive(Deserialize)]
struct State {
    enabled: bool,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    at: String,
    kind: String,
    deleted: u64,
    targets: u64,
    failed: u64,
    #[serde(default)]
    capped: bool,
}

pub(in super::super) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/media-sweep".to_owned()])
}

/// The lines of a preview or a run, filled in by the script from what the endpoint answered (`data-out`).
fn summary(kind: &str) -> AnyView {
    let t = use_t("media-sweep");
    let out = ["sweep-", kind].concat();
    let counted = if kind == "media" {
        vec![
            (
                "",
                t.s("line-rows", "{{scanned}} rows looked at, {{kept}} kept because something still uses them")
                    .replace("{{scanned}}", "{{summary.scanned}}")
                    .replace("{{kept}}", "{{summary.kept}}"),
            ),
            (
                "",
                t.s("line-rules", "{{pending}} never attached, {{soft}} from deleted posts past the recycle bin, {{hard}} from posts that are gone")
                    .replace("{{pending}}", "{{summary.byRule.orphan-pending}}")
                    .replace("{{soft}}", "{{summary.byRule.soft-deleted-post}}")
                    .replace("{{hard}}", "{{summary.byRule.hard-deleted-post}}"),
            ),
        ]
    } else {
        vec![(
            "",
            t.s("line-clips-2", "{{listed}} clips looked at, {{referenced}} in use, {{young}} under a week old, {{noTime}} with no time")
                .replace("{{listed}}", "{{summary.listed}}")
                .replace("{{referenced}}", "{{summary.referenced}}")
                .replace("{{young}}", "{{summary.tooNew}}")
                .replace("{{noTime}}", "{{summary.noTime}}"),
        )]
    };
    let lines = counted.into_iter().map(|(_, said)| view! { <p data-say=said></p> }).collect_view();
    let would = t.s("line-would", "{{number}} would be deleted").replace("{{number}}", "{{summary.targets}}");
    let done = t
        .s("line-done", "{{deleted}} deleted, {{failed}} failed (they stay and are tried again)")
        .replace("{{deleted}}", "{{summary.deleted}}")
        .replace("{{failed}}", "{{summary.failed}}");
    view! {
        <div id=out class="dk-sheet" data-keep="" aria-live="polite" hidden="">
            <template>
                {lines}
                <p data-if="summary.dryRun" data-say=would></p>
                <p data-unless="summary.dryRun" data-say=done></p>
                <p data-if="summary.capped">
                    {t.s("line-capped", "The limit for one run was reached; the rest waits for the next run.")}
                </p>
                <ul class="dk-pre" data-list="summary.sampleKeys"></ul>
            </template>
            <div></div>
        </div>
    }
    .into_any()
}

fn sweep(kind: &'static str, title: &'static str, about: &'static str, limit: &'static str) -> AnyView {
    let t = use_t("media-sweep");
    let out = ["#sweep-", kind].concat();
    let body = if kind == "media" {
        t.s("confirm-body-media", "Deletes up to {{limit}} stored uploads nobody uses, oldest first, with their smaller sizes. This cannot be undone. Preview first to see which.")
    } else {
        t.s("confirm-body-clips", "Looks at up to {{limit}} pronunciation clips and deletes those no profile uses that are over a week old. This cannot be undone. Preview first to see which.")
    }
    .replace("{{limit}}", limit);
    let preview = Act::post(t.s("preview-action", "Preview"), "/api/admin/media-sweep/preview")
        .body(json!({ "kind": kind }))
        .out(out.clone())
        .then("none")
        .done(t.s("preview-made", "Preview made."))
        .view();
    let run = Act::post(t.s("run-action", "Run now"), "/api/admin/media-sweep/run")
        .body(json!({ "kind": kind }))
        .ask(t.s("confirm-title", "Run the sweep now?"), body)
        .danger()
        .out(out)
        .done(t.s("run-finished", "The sweep finished."))
        .view();
    desk::section(
        title,
        view! { <p class="dk-note">{about}</p> <p class="dk-rows__do">{preview} {run}</p> {summary(kind)} },
    )
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("media-sweep");
    let state = answers.found::<State>(1);
    let schedule = match &state {
        None => desk::trouble(),
        Some(s) => {
            let said = if s.enabled {
                t.s("flag-on", "The scheduled sweeps are on.")
            } else {
                t.s("flag-off", "The scheduled sweeps are off. Nothing runs at night.")
            };
            view! {
                <p>
                    {said} " " <a href=localized("/admin/flags")>{t.s("flags-link", "Flags")}</a>
                </p>
            }
            .into_any()
        }
    };
    let runs = state.map(|s| {
        if s.runs.is_empty() {
            return desk::empty(t.s("runs-empty-title", "No runs yet"));
        }
        let rows = s
            .runs
            .iter()
            .map(|r| {
                let kind =
                    if r.kind == "media" { t.s("run-kind-media", "Uploads") } else { t.s("run-kind-clips", "Clips") };
                let said = t
                    .with(
                        "run-row",
                        "{{deleted}} deleted of {{targets}} chosen, {{failed}} failed",
                        &[
                            ("deleted", &desk::num(r.deleted)),
                            ("targets", &desk::num(r.targets)),
                            ("failed", &desk::num(r.failed)),
                        ],
                    )
                    .into_owned();
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <p class="dk-line"><b>{kind}</b> {desk::when(&r.at)}</p>
                            <p class="dk-note">{said}</p>
                        </div>
                        {r.capped.then(|| desk::badge(t.s("run-capped", "limit reached"), Tone::Warn))}
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    });
    let body = view! {
        {desk::section(
            t.s("schedule-title", "Scheduled sweeps"),
            view! {
                <p class="dk-note">
                    {t.s("schedule-description", "The uploads sweep runs nightly and the clip sweep weekly, once the media-sweep flag is on.")}
                </p>
                {schedule}
            },
        )}
        {sweep(
            "media",
            t.s("media-title", "Uploads nobody uses"),
            t.s("media-description", "Uploads never attached to a post after a day, and the pictures of posts deleted past their recycle-bin window. A picture a scheduled post, a flashcard or a build page still uses is kept."),
            "2,000",
        )}
        {sweep(
            "clips",
            t.s("clips-title", "Pronunciation clips"),
            t.s("clips-description", "Recordings that no profile names any more and that are over a week old."),
            "5,000",
        )}
        {runs.map(|runs| desk::section(t.s("runs-title", "Last runs"), view! {
            <p class="dk-note">
                {t.s("runs-description", "Runs started from this page. The scheduled runs are in the jobs log, as counts only.")}
            </p>
            {runs}
        }))}
    };
    let frame = Frame::of("/admin/media-sweep").title(t.s("page-title", "Media sweep")).about(t.s(
        "page-description",
        "Stored uploads nobody uses, removed on a schedule. Preview what a run would delete before it runs.",
    ));
    desk::page(address, answers, frame, body)
}
