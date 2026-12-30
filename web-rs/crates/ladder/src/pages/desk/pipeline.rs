//! /rmhladder/pipeline: the applications as a rack, and the drawer of the one picked.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::Address;
use site_ui::dates::{Day, Moment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn, Page, drawn};

use super::{answer, head, kit, offers, own_job};

const CLIMB: [&str; 7] = ["not_applied", "planning", "applied", "networking", "interviewing", "final_round", "offer"];
const OFF: [&str; 2] = ["rejected", "withdrawn"];

pub const PAGE: Page = Page {
    path: "/rmhladder/pipeline",
    route: "/rmhladder/pipeline",
    title: "Pipeline | RMH Ladder | RMH Studios",
    script: true,
    bare: true,
    parts: &["ladder_desk"],
    member_asks: Some(|_| vec!["/api/rmhladder/pipeline".to_owned()]),
    draw,
    ..site_ui::pages::PAGE
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Read {
    applications: Vec<Value>,
    resume_versions: Vec<Version>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    id: String,
    filename: String,
    version_number: i64,
    resume_name: String,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn stage_label(stage: &str) -> String {
    let words = use_t("c-rmhladder");
    match stage {
        "not_applied" => words.s("pipeline.stage.notApplied", "Not applied"),
        "planning" => words.s("pipeline.stage.planning", "Planning"),
        "applied" => words.s("pipeline.stage.applied", "Applied"),
        "networking" => words.s("pipeline.stage.networking", "Networking"),
        "interviewing" => words.s("pipeline.stage.interviewing", "Interviewing"),
        "final_round" => words.s("pipeline.stage.finalRound", "Final round"),
        "offer" => words.s("pipeline.stage.offer", "Offer"),
        "rejected" => words.s("pipeline.stage.rejected", "Rejected"),
        "withdrawn" => words.s("pipeline.stage.withdrawn", "Withdrawn"),
        other => return other.to_owned(),
    }
    .to_owned()
}

/// The rail mark with `lit`'s rung lit; rung 1 is the foot.
fn rail(lit: usize) -> AnyView {
    let y = |n: usize| 25.0 - (n as f64 - 1.0) * 3.7;
    view! {
        <svg class="lx-rail lxr-bay__rail" viewBox="0 0 20 28" aria-hidden="true" focusable="false">
            <path class="lx-rail__side" d="M3.5 0.5V27.5M16.5 0.5V27.5"></path>
            {(1..=7)
                .map(|n| view! { <path class="lx-rail__rung" d=format!("M3.5 {}H16.5", y(n))></path> })
                .collect_view()}
            <path
                class="lx-rail__rung lx-rail__rung--lit"
                d=format!("M1.2 {}H18.8", y(1))
                style=format!("transform:translateY({}px)", y(lit) - y(1))
            ></path>
        </svg>
    }
    .into_any()
}

fn blade(app: &Value) -> AnyView {
    let site = use_t("site");
    let words = use_t("c-rmhladder");
    let job = &app["job"];
    let company = job["company"]["name"].as_str();
    let title = job["title"].as_str().unwrap_or_else(|| site.s("ladder.pipeline.untitled", "Untitled role")).to_owned();
    let status = text(&app["status"]);
    let at = company.map(|c| format!(" {} {c}", site.s("ladder.pipeline.at", "at"))).unwrap_or_default();
    let label = site
        .with(
            "ladder.pipeline.cardLabel",
            "{{title}}{{company}} — {{stage}}. Arrow up or down moves stage.",
            &[("title", &title), ("company", &at), ("stage", &stage_label(&status))],
        )
        .into_owned();
    let date = app["appliedDate"].as_str().and_then(Moment::read).map(|moment| moment.day(Day::Short));
    view! {
        <button
            type="button"
            class="lxr-blade"
            data-ground="paper"
            data-app-id=text(&app["id"])
            data-stage=status
            data-company=company.unwrap_or_default().to_owned()
            data-role=job["title"].as_str().unwrap_or_default().to_owned()
            data-offer=(!app["offer"].is_null()).then_some("")
            aria-pressed="false"
            aria-label=label
        >
            <span class="lxr-blade__lamp" aria-hidden="true"></span>
            <span class="lxr-blade__text">
                <span class="lxr-blade__company" dir="auto">
                    {company.unwrap_or("—").to_owned()}
                </span>
                <span class="lxr-blade__title" dir="auto">
                    {title}
                </span>
            </span>
            <span class="lxr-blade__meta">
                {own_job::is_own(job).then(own_job::yours)}
                {(!app["offer"].is_null())
                    .then(|| {
                        view! { <span class="lxr-blade__flag">{words.s("pipeline.hasOffer", "Offer on file")}</span> }
                    })}
                {date.map(|date| view! { <span class="lxr-blade__date">{date}</span> })}
            </span>
        </button>
    }
    .into_any()
}

fn rack(apps: &[Value]) -> AnyView {
    let site = use_t("site");
    let words = use_t("c-rmhladder");
    let at = |stage: &str| apps.iter().filter(|app| app["status"].as_str() == Some(stage)).collect::<Vec<_>>();
    let cold: Vec<&Value> = OFF.iter().flat_map(|stage| at(stage)).collect();
    let bays = CLIMB
        .iter()
        .enumerate()
        .rev()
        .map(|(index, stage)| {
            let rung = index + 1;
            let here = at(stage);
            let head = format!("lxr-bay-{stage}");
            let labelled_by = head.clone();
            let count = here.len();
            view! {
                <li
                    class="lxr-bay"
                    data-stage=*stage
                    data-empty=if count == 0 { "true" } else { "false" }
                    aria-labelledby=labelled_by
                >
                    <span class="lxr-bay__u" aria-hidden="true">
                        {rail(rung)}
                        <span class="lxr-bay__n">
                            {words.with("pipeline.rungNumber", "{{n}}", &[("n", &rung)]).into_owned()}
                        </span>
                    </span>
                    <h2 id=head class="lxr-bay__plate">
                        <span class="lxr-bay__name">{stage_label(stage)}</span>
                        <span
                            class="lxr-bay__count"
                            aria-label=words
                                .count("pipeline.inBay", "{{count}} application", "{{count}} applications", count)
                                .into_owned()
                        >
                            {format!("{count:02}")}
                        </span>
                    </h2>
                    <div class="lxr-bay__face">
                        {if here.is_empty() {
                            view! { <span class="lxr-bay__blank">{words.s("pipeline.emptyBay", "Empty bay")}</span> }
                                .into_any()
                        } else {
                            here.iter().map(|app| blade(app)).collect_view().into_any()
                        }}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <div class="lxr-rack">
            <ol class="lxr-frame" aria-label=site.s("ladder.pipeline.ladderLabel", "Application ladder, bottom to top")>
                {bays}
            </ol>
            <aside class="lxr-shelf" aria-label=site.s("ladder.pipeline.offLadder", "Off the ladder")>
                <h2 class="lxr-shelf__head">{words.s("pipeline.coldShelf", "Cold shelf")}</h2>
                <p class="lxr-shelf__sub">{words.s("pipeline.coldShelfSub", "Rejected and withdrawn")}</p>
                {if cold.is_empty() {
                    view! {
                        <p class="lxr-shelf__empty">
                            {site.s("ladder.pipeline.offLadderEmpty", "Nothing here. Keep climbing.")}
                        </p>
                    }
                        .into_any()
                } else {
                    view! {
                        <div class="lxr-shelf__list">
                            {cold
                                .iter()
                                .map(|app| {
                                    view! {
                                        <div class="lxr-shelf__item">
                                            <span class="lxr-shelf__stage">{stage_label(&text(&app["status"]))}</span>
                                            {blade(app)}
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                        .into_any()
                }}
            </aside>
        </div>
    }
    .into_any()
}

/// A `<label class="rl-field">` over one control.
fn field(id: &'static str, label: &'static str, control: AnyView) -> AnyView {
    view! {
        <label class="rl-field" for=id>
            <span class="rl-label">{label}</span>
            {control}
        </label>
    }
    .into_any()
}

fn entry(id: &'static str, kind: &'static str, name: &'static str, value: String) -> AnyView {
    view! { <input data-slot="lx-input" class="lx-field" id=id type=kind name=name data-lx-field=name value=value /> }
        .into_any()
}

/// The drawer of one application, cloned when its blade is picked.
fn editor(app: &Value, versions: &[Version], own: usize) -> AnyView {
    let site = use_t("site");
    let offers_words = use_t("ladder-offers");
    let job = &app["job"];
    let id = text(&app["id"]);
    let status = text(&app["status"]);
    let dates: Vec<String> = app["interviewDates"].as_array().into_iter().flatten().map(text).collect();
    let labels: serde_json::Map<String, Value> =
        versions.iter().map(|v| (v.id.clone(), json!(format!("{} · v{}", v.resume_name, v.version_number)))).collect();
    let day = |value: &Value| value.as_str().map(|at| at.chars().take(10).collect::<String>()).unwrap_or_default();
    let mut resume = vec![(String::new(), site.s("ladder.pipeline.noneSelected", "None selected").to_owned())];
    resume.extend(
        versions.iter().map(|v| (v.id.clone(), format!("{} · v{} · {}", v.resume_name, v.version_number, v.filename))),
    );
    let remove = site.s("ladder.pipeline.removeInterview", "Remove interview {{date}}");
    let offer = (status == "offer").then(|| {
        if app["offer"].is_null() {
            view! {
                <button
                    type="button"
                    data-slot="lx-button"
                    data-variant="default"
                    data-size="default"
                    class="lx-btn"
                    data-lx-record=id.clone()
                >
                    {offers_words.s("pipeline.recordOffer", "Record the offer")}
                </button>
            }
            .into_any()
        } else {
            view! {
                <a data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" href="/rmhladder/offers">
                    {offers_words.s("pipeline.viewOffer", "View the offer")}
                </a>
            }
            .into_any()
        }
    });
    view! {
        <template data-lx-editor=id.clone()>
            <aside
                class="rl-app-editor lxr-drawer"
                aria-label=site.s("ladder.pipeline.details", "Application details")
                data-app=id.clone()
                data-job=text(&app["jobId"])
                data-status=status.clone()
                data-dates=json!(dates).to_string()
                data-resumes=Value::Object(labels).to_string()
            >
                <div class="rl-app-editor__head">
                    <div>
                        <p class="rl-label" dir="auto">
                            {job["company"]["name"]
                                .as_str()
                                .unwrap_or_else(|| site.s("ladder.pipeline.application", "Application"))
                                .to_owned()}
                        </p>
                        <h2 class="site-section-label rl-app-editor__title" dir="auto">
                            {job["title"]
                                .as_str()
                                .unwrap_or_else(|| site.s("ladder.pipeline.untitled", "Untitled role"))
                                .to_owned()}
                        </h2>
                    </div>
                    <button
                        type="button"
                        data-slot="lx-button"
                        data-variant="ghost"
                        data-size="icon-sm"
                        class="lx-btn"
                        data-lx-act="editor-close"
                        aria-label=site.s("ladder.pipeline.close", "Close editor")
                    >
                        {icon(Icon::X, "")}
                    </button>
                </div>
                {own_job::is_own(job).then(|| own_job::controls(job, own, None))}
                {field(
                    "rl-app-status",
                    site.s("ladder.pipeline.stage", "Stage"),
                    kit::select(
                        "rl-app-status",
                        "default",
                        None,
                        "status",
                        CLIMB.iter().chain(&OFF).map(|s| ((*s).to_owned(), stage_label(s))).collect(),
                        &status,
                    ),
                )}
                {offer}
                {field(
                    "rl-app-applied",
                    site.s("ladder.pipeline.appliedDate", "Applied date"),
                    entry("rl-app-applied", "date", "appliedDate", day(&app["appliedDate"])),
                )}
                {field(
                    "rl-app-followup",
                    site.s("ladder.pipeline.followUpDate", "Follow-up date"),
                    entry("rl-app-followup", "date", "followUpDate", day(&app["followUpDate"])),
                )}
                {field(
                    "rl-app-resume-version-id",
                    site.s("ladder.pipeline.resume", "Submitted resume"),
                    kit::select(
                        "rl-app-resume-version-id",
                        "default",
                        None,
                        "resumeVersionId",
                        resume,
                        app["resumeVersionId"].as_str().unwrap_or_default(),
                    ),
                )}
                <div class="rl-field">
                    <span class="rl-label">{site.s("ladder.pipeline.interviews", "Interviews")}</span>
                    <div class="flex flex-wrap gap-2">
                        <input
                            data-slot="lx-input"
                            class="lx-field w-auto min-w-0 flex-1"
                            id="rl-app-interview"
                            name="interview"
                            aria-label=site.s("ladder.pipeline.interviewAt", "Interview date and time")
                            type="datetime-local"
                        />
                        <button
                            type="button"
                            data-slot="lx-button"
                            data-variant="default"
                            data-size="default"
                            class="lx-btn"
                            data-lx-act="interview-add"
                            disabled=true
                        >
                            {site.s("ladder.pipeline.addInterview", "Add interview")}
                        </button>
                    </div>
                    <div class="flex flex-wrap gap-2">
                        {dates
                            .iter()
                            .enumerate()
                            .map(|(index, at)| {
                                view! {
                                    <span class="inline-flex items-center gap-2 rounded-site-sm border border-site-accent/30 bg-site-bg-subtle py-1 pr-1 pl-3 text-sm">
                                        <time data-datetime=at.clone()>{at.clone()}</time>
                                        <button
                                            type="button"
                                            class="touch-target inline-flex size-8 items-center justify-center rounded-site-sm text-site-text-muted transition-colors hover:text-site-text"
                                            aria-label=remove
                                            data-say-label=remove
                                            data-at=at.clone()
                                            data-lx-act="interview-remove"
                                            data-index=index
                                        >
                                            {icon(Icon::X, "size-4")}
                                        </button>
                                    </span>
                                }
                            })
                            .collect_view()}
                    </div>
                </div>
                {field(
                    "rl-app-referralName",
                    site.s("ladder.pipeline.referral", "Referral"),
                    entry("rl-app-referralName", "text", "referralName", text(&app["referralName"])),
                )}
                {field(
                    "rl-app-contactEmail",
                    site.s("ladder.pipeline.contactEmail", "Contact email"),
                    entry("rl-app-contactEmail", "text", "contactEmail", text(&app["contactEmail"])),
                )}
                {field(
                    "rl-app-notes",
                    site.s("ladder.pipeline.notes", "Notes"),
                    kit::textarea("rl-app-notes", "notes", 4, None, app["notes"].as_str().unwrap_or_default()),
                )}
            </aside>
        </template>
    }
    .into_any()
}

fn export(href: &'static str, mark: Icon, label: &'static str) -> AnyView {
    view! {
        <a data-slot="lx-button" data-variant="default" data-size="sm" class="lx-btn min-h-11" href=href download="">
            {icon(mark, "")}
            " "
            {label}
        </a>
    }
    .into_any()
}

fn draw(_address: &Address, answers: &Answers) -> Option<Drawn> {
    let read: Read = answer(answers)?;
    let site = use_t("site");
    let words = use_t("c-rmhladder");
    let apps = &read.applications;
    let own = apps.iter().filter(|app| own_job::is_own(&app["job"])).count();
    let status = |app: &Value| app["status"].as_str().unwrap_or_default().to_owned();
    let interviewing = apps.iter().filter(|app| matches!(status(app).as_str(), "interviewing" | "final_round")).count();
    let offered = apps.iter().filter(|app| status(app) == "offer").count();
    let total = apps.len();
    let stats = words
        .with(
            "pipeline.stats",
            "{{total}} racked, {{live}} in interviews, {{offers}} with an offer",
            &[("total", &total), ("live", &interviewing), ("offers", &offered)],
        )
        .into_owned();
    let empty = apps.is_empty().then(|| {
        view! {
            <div class="lxr-empty">
                {kit::empty_state(
                    site.s("ladder.pipeline.empty", "No applications yet").to_owned(),
                    site
                        .s("ladder.pipeline.emptyHint", "Mark a job as applied from the Jobs page and it appears on the ladder.")
                        .to_owned(),
                    None,
                )}
            </div>
        }
    });
    let band = (!apps.is_empty()).then(|| {
        view! {
            <div class="lxr-band" data-ground="board">
                <div class="lxr-wrap">
                    <div class="lxr-layout" data-open="false">
                        {rack(apps)}
                    </div>
                </div>
            </div>
        }
    });
    let body = view! {
        <div
            class="lxp-rack lx-neutral"
            data-ground="paper"
            data-lx-desk="pipeline"
            data-say-moved=site.s("ladder.pipeline.moved", "Moved to {{stage}}")
            data-say-failed=site.s("ladder.pipeline.saveFailed", "Save failed")
        >
            <div class="lxr-wrap lxr-paper">
                <header class="lxr-head">
                    <div>
                        <h1 class="lxr-head__title">{words.s("pipeline.title", "Every application in its bay")}</h1>
                        <p class="lxr-head__stats" data-lx-swap="stats">
                            {stats}
                        </p>
                    </div>
                    <div class="lxr-head__tools">
                        <div class="contents" data-lx-swap="add">
                            {own_job::add_button(own)}
                        </div>
                        {export(
                            "/api/rmhladder/export?kind=applications",
                            Icon::Download,
                            site.s("ladder.pipeline.exportApplications", "Export applications"),
                        )}
                        {export(
                            "/api/rmhladder/calendar",
                            Icon::CalendarDays,
                            site.s("ladder.pipeline.exportCalendar", "Export calendar"),
                        )}
                    </div>
                </header>
                <hr class="lxs-rule" aria-hidden="true" />
                <p aria-live="polite" class="rl-visually-hidden" data-lx-live=""></p>
                <div class="contents" data-lx-swap="empty">
                    {empty}
                </div>
            </div>
            <div class="contents" data-lx-swap="band">
                {band}
            </div>
            <div data-lx-swap="templates" hidden=true>
                {apps.iter().map(|app| editor(app, &read.resume_versions, own)).collect_view()}
                {offers::record_form()}
            </div>
        </div>
    }
    .into_any();
    Some(drawn(crate::pages::shell::frame(body))?.with_head(head("Pipeline | RMH Ladder", PAGE.path)))
}
