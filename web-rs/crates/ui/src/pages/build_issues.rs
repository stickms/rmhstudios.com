//! /builds/$slug/issues (`BuildIssues.tsx`), a plain ledger: how many are open, set large, and a row an issue that
//! unfolds where it is. The filters, the form and the creator's controls are in `browser/build_issues.rs`, which has
//! the list drawn again here after a change.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{EmptyState, RelativeTime};
use crate::viewer::use_user;

const FILTERS: [&str; 7] = ["all", "open", "confirmed", "fixed", "wont_fix", "duplicate", "closed"];
const STATUSES: [&str; 5] = ["open", "confirmed", "fixed", "wont_fix", "duplicate"];

#[derive(Deserialize, Default)]
#[serde(default)]
struct Of {
    id: String,
    slug: String,
    title: String,
    visibility: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Named {
    id: String,
    version: String,
    title: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Reporter {
    name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Rights {
    can_edit: bool,
    can_close: bool,
    can_set_status: bool,
    can_hide: bool,
    can_vote: bool,
    can_report: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Issue {
    id: String,
    title: String,
    body: String,
    steps: Option<String>,
    platform: String,
    status: String,
    version: Option<Named>,
    fixed_in: Option<Named>,
    duplicate_of: Option<Named>,
    wont_fix_reason: Option<String>,
    hidden: bool,
    vote_count: u64,
    voted: bool,
    created_at: String,
    reporter: Reporter,
    rights: Rights,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct List {
    items: Vec<Issue>,
    next_cursor: Option<String>,
    counts: HashMap<String, u64>,
    can_report: bool,
    releases: Vec<Named>,
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = segment(address.param("slug"));
    vec![["/api/builds/", &id, "/issue-head"].concat(), ["/api/builds/", &id, "/issues"].concat()]
}

fn status_word(t: T, status: &str) -> &'static str {
    match status {
        "confirmed" => t.s("status-confirmed", "Confirmed"),
        "fixed" => t.s("status-fixed", "Fixed"),
        "wont_fix" => t.s("status-wont-fix", "Won't fix"),
        "duplicate" => t.s("status-duplicate", "Duplicate"),
        "closed" => t.s("status-closed", "Closed by reporter"),
        _ => t.s("status-open", "Open"),
    }
}

fn platform_word(t: T, platform: &str) -> &'static str {
    match platform {
        "phone" => t.s("platform-phone", "Phone browser"),
        "tablet" => t.s("platform-tablet", "Tablet browser"),
        _ => t.s("platform-desktop", "Desktop browser"),
    }
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let path = ["/builds/", &segment(address.param("slug")), "/issues"].concat();
    let build = match answers.said::<Of>(0)? {
        Said::Found(build) => build,
        Said::Missing => {
            let t = use_t("c-ui");
            let head = Head {
                title: "Build issues | RMH Studios".into(),
                path,
                hidden: true,
                no_canonical: true,
                ..Head::default()
            };
            let view = view! {
                <div data-slot="site-main-column" class="bd-page w-full min-w-0 pb-dock">
                    <EmptyState title=t.s("not-found-title", "Page not found") />
                </div>
            };
            return Some(Drawn { view: view.into_any(), head: Some(head), status: 404 });
        }
    };
    let list: List = answers.found(1)?;
    // An unlisted build is reachable only by its link, and a private one only by its maker: neither is indexed.
    let head = Head {
        title: ["Issues | ", &build.title].concat(),
        description: ["Bugs reported on ", &build.title, ", and whether the creator has fixed them."].concat(),
        path,
        image: None,
        noindex: build.visibility != "PUBLIC",
        hidden: build.visibility != "PUBLIC",
        ..Head::default()
    };
    drawn(view(build, list)).map(|page| page.with_head(head))
}

fn view(build: Of, list: List) -> impl IntoView {
    let t = use_t("build-issues");
    let signed_in = use_user().is_some();
    let back_to = ["/builds/", &segment(&build.slug)].concat();
    let report = if !signed_in {
        view! {
            <p class="bd-note">
                <a href=localized("/login")>{t.s("sign-in", "Sign in")}</a>
                " "
                {t.s("to-report", "to report an issue.")}
            </p>
        }
        .into_any()
    } else if list.can_report {
        view! {
            <button type="button" data-slot="button" data-variant="primary" class=Variant::Default.class(Size::Default) data-bi="new">
                {t.s("report-issue", "Report an issue")}
            </button>
        }
        .into_any()
    } else {
        view! { <p class="bd-note">{t.s("cannot-report", "You cannot report issues on this build.")}</p> }.into_any()
    };
    let open = list.counts.get("open").copied().unwrap_or(0);
    view! {
        <div data-slot="site-main-column" class="bd-page bi-page w-full min-w-0 pb-dock" data-issues=build.id.clone()>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="bd-head bi-head">
                <a class="bd-back" href=localized(&back_to)>
                    {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                    <span>{t.s("back-to-build", "Back to the build")}</span>
                </a>
                <h1 class="bd-title" style=crate::layout::poster(t.s("page-title", "Issues"))>{t.s("page-title", "Issues")}</h1>
                <p class="bd-said" dir="auto">{build.title.clone()}</p>
                <p class="bi-open" aria-hidden="true">
                    <b data-open="">{open.to_string()}</b>
                    <span>{t.s("status-open", "Open")}</span>
                </p>
                <div class="bi-report">{report}</div>
            </header>
            <section aria-labelledby="build-issues-heading">
                <h2 id="build-issues-heading" class="sr-only">{t.s("heading", "Issues")}</h2>
                <div class="bi-controls">
                    {tabs(&list, "all")}
                    <label class="bi-sort">
                        <span>{t.s("sort-label", "Sort")}</span>
                        <select data-slot="select" data-bi-sort="">
                            <option value="newest">{t.s("sort-newest", "Newest")}</option>
                            <option value="popular">{t.s("sort-popular", "Most see this too")}</option>
                        </select>
                    </label>
                </div>
                <div data-bi-list="">{rows(&list, "all")}</div>
            </section>
            {form(&list.releases)}
            <span
                hidden=""
                data-bi-said=""
                data-load-failed=t.s("load-failed", "Could not load the issues.")
                data-retry=t.s("retry", "Try again")
            ></span>
        </div>
    }
}

fn tabs(list: &List, chosen: &str) -> impl IntoView + use<> {
    let t = use_t("build-issues");
    let items = FILTERS
        .iter()
        .map(|&filter| {
            let words = if filter == "all" { t.s("filter-all", "All") } else { status_word(t, filter) };
            let count = list.counts.get(filter).copied().unwrap_or(0);
            view! {
                <button type="button" role="tab" data-filter=filter aria-selected=if filter == chosen { "true" } else { "false" }>
                    {words}
                    <small>{count.to_string()}</small>
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="bi-tabs" role="tablist" aria-label=t.s("filter-label", "Filter issues by status")>
            {items}
        </div>
    }
}

fn rows(list: &List, filter: &str) -> impl IntoView + use<> {
    let t = use_t("build-issues");
    let items = if list.items.is_empty() {
        let title = if filter == "all" {
            t.s("empty-title", "No issues reported")
        } else {
            t.s("empty-filtered-title", "No issues with this status")
        };
        view! { <EmptyState title=title /> }.into_any()
    } else {
        let all: Vec<Named> = list
            .items
            .iter()
            .map(|i| Named { id: i.id.clone(), version: String::new(), title: i.title.clone() })
            .collect();
        let rows: Vec<_> = list.items.iter().map(|issue| row(issue, &list.releases, &all)).collect();
        view! { <ul class="bi-list">{rows}</ul> }.into_any()
    };
    let more = list.next_cursor.clone().map(|cursor| {
        view! {
            <button type="button" data-slot="button" class=[Variant::Default.class(Size::Default), " bd-more"].concat() data-bi="more" data-cursor=cursor>
                {t.s("load-more", "Show more")}
            </button>
        }
    });
    view! {
        {items}
        {more}
    }
}

fn row(issue: &Issue, releases: &[Named], all: &[Named]) -> impl IntoView + use<> {
    let t = use_t("build-issues");
    let signed_in = use_user().is_some();
    let name = issue.reporter.name.clone().unwrap_or_else(|| t.s("deleted-user", "Deleted user").to_owned());
    let version = issue.version.as_ref().map(|v| view! { " · " <bdi>{v.version.clone()}</bdi> });
    let status_line = match (&issue.status[..], &issue.fixed_in) {
        ("fixed", Some(release)) => {
            t.with("status-line-fixed", "Fixed in {{version}}", &[("version", &release.version)]).into_owned()
        }
        (status, _) => status_word(t, status).to_owned(),
    };
    let duplicate = issue.duplicate_of.as_ref().filter(|_| issue.status == "duplicate").map(|other| {
        view! { " · " {t.s("status-line-duplicate-of", "Duplicate of")} " " <bdi>{other.title.clone()}</bdi> }
    });
    let reason = issue
        .wont_fix_reason
        .clone()
        .filter(|r| issue.status == "wont_fix" && !r.is_empty())
        .map(|r| view! { " · " <bdi>{r}</bdi> });
    let steps = issue.steps.clone().filter(|s| !s.is_empty());
    let held_steps = steps.clone().unwrap_or_default();
    let act = |name: &'static str, words: &'static str| {
        view! {
            <button type="button" data-slot="button" class=Variant::Ghost.class(Size::Default) data-bi=name>
                {words}
            </button>
        }
    };
    let vote = (issue.rights.can_vote || issue.voted).then(|| {
        let words =
            if issue.voted { t.s("seen-too-undo", "You see this too") } else { t.s("seen-too", "I see this too") };
        view! {
            <button
                type="button"
                data-slot="button"
                class=Variant::Default.class(Size::Default)
                data-bi="vote"
                aria-pressed=if issue.voted { "true" } else { "false" }
                disabled=!signed_in
            >
                {words}
            </button>
        }
    });
    let edit = issue.rights.can_edit.then(|| act("edit", t.s("edit", "Edit")));
    let close = issue.rights.can_close.then(|| act("close", t.s("close", "Close issue")));
    let hide = issue.rights.can_hide.then(|| {
        if issue.hidden { act("unhide", t.s("unhide", "Show to everyone")) } else { act("hide", t.s("hide", "Hide")) }
    });
    let report = issue.rights.can_report.then(|| act("report", t.s("report", "Report to moderators")));
    let editor = issue.rights.can_set_status.then(|| status_editor(issue, releases, all));
    view! {
        <li
            class="bi-issue"
            data-issue=issue.id.clone()
            data-status=issue.status.clone()
            data-title=issue.title.clone()
            data-body=issue.body.clone()
            data-steps=held_steps
            data-platform=issue.platform.clone()
            data-version=issue.version.as_ref().map(|v| v.id.clone()).unwrap_or_default()
        >
            <details>
                <summary>
                    <span class="bi-what">
                        <span class="bi-title" dir="auto">{issue.title.clone()}</span>
                        <span class="t-meta">
                            {status_word(t, &issue.status)}
                            {version}
                            " · "
                            <bdi>{name}</bdi>
                            " · "
                            {Moment::read(&issue.created_at).map(|at| view! { <RelativeTime at=at /> })}
                            {issue.hidden.then(|| view! { " · " {t.s("hidden", "Hidden by the creator")} })}
                        </span>
                    </span>
                    <span class="bi-votes">
                        {t.with("seen-too-count", "{{votes}} see this too", &[("votes", &issue.vote_count)]).into_owned()}
                    </span>
                </summary>
                <div class="bi-body">
                    <p class="t-meta">{status_line}{duplicate}{reason}</p>
                    <p class="bd-words" dir="auto">{issue.body.clone()}</p>
                    {steps
                        .map(|steps| {
                            view! {
                                <h3 class="t-label">{t.s("steps-heading", "Steps to reproduce")}</h3>
                                <p class="bd-words" dir="auto">{steps}</p>
                            }
                        })}
                    <p class="t-meta">{platform_word(t, &issue.platform)}</p>
                    <div class="bi-acts">{vote}{edit}{close}{hide}{report}</div>
                    {editor}
                </div>
            </details>
        </li>
    }
}

/// The creator's controls: a status, and with it the release it was fixed in, the issue it repeats or a reason.
fn status_editor(issue: &Issue, releases: &[Named], all: &[Named]) -> impl IntoView + use<> {
    let t = use_t("build-issues");
    let now = if issue.status == "closed" { "open" } else { issue.status.as_str() }.to_owned();
    let states = STATUSES
        .iter()
        .map(|&s| view! { <option value=s selected=s == now>{status_word(t, s)}</option> })
        .collect_view();
    let fixed_in = issue.fixed_in.as_ref().map(|v| v.id.clone());
    let versions = releases
        .iter()
        .map(|r| view! { <option value=r.id.clone() selected=fixed_in.as_ref() == Some(&r.id)>{r.version.clone()}</option> })
        .collect_view();
    let of = issue.duplicate_of.as_ref().map(|v| v.id.clone());
    let others = all
        .iter()
        .filter(|o| o.id != issue.id)
        .map(|o| view! { <option value=o.id.clone() selected=of.as_ref() == Some(&o.id)>{o.title.clone()}</option> })
        .collect_view();
    let shown = |status: &str| now != status;
    view! {
        <form class="bi-status" data-bi-status="" data-expected=issue.status.clone()>
            <label>
                <span>{t.s("set-status", "Status")}</span>
                <select data-slot="select" name="status">{states}</select>
            </label>
            <label data-when="fixed" hidden=shown("fixed")>
                <span>{t.s("fixed-in", "Fixed in")}</span>
                <select data-slot="select" name="fixedInId">{versions}</select>
            </label>
            <label data-when="duplicate" hidden=shown("duplicate")>
                <span>{t.s("duplicate-of", "Duplicate of")}</span>
                <select data-slot="select" name="duplicateOfId">{others}</select>
            </label>
            <label data-when="wont_fix" hidden=shown("wont_fix")>
                <span>{t.s("wont-fix-reason", "Reason (optional)")}</span>
                <input data-slot="input" name="reason" dir="auto" maxlength="200" value=issue.wont_fix_reason.clone() />
            </label>
            <button type="submit" data-slot="button" data-variant="primary" class=Variant::Default.class(Size::Default)>
                {t.s("save-status", "Save status")}
            </button>
        </form>
    }
}

/// The report form's body, which the browser opens in a dialog, empty or filled from a row.
fn form(releases: &[Named]) -> impl IntoView + use<> {
    let t = use_t("build-issues");
    let versions = (!releases.is_empty()).then(|| {
        view! {
            <label>
                <span>{t.s("field-version", "Version")}</span>
                <select data-slot="select" name="versionId">
                    {releases.iter().map(|r| view! { <option value=r.id.clone()>{r.version.clone()}</option> }).collect_view()}
                </select>
            </label>
        }
    });
    view! {
        <template data-issue-form="">
            <h2 data-dialog-title="" class="t-heading" data-new=t.s("report-title", "Report an issue") data-edit=t.s("edit-title", "Edit issue")></h2>
            <p data-dialog-description="" class="t-meta">
                {t.s("form-hint", "Say what went wrong and how to make it happen again. The creator and other players can read it.")}
            </p>
            <form
                class="bd-form"
                data-bi-form=""
                data-sent=t.s("sent", "Issue reported")
                data-saved=t.s("saved", "Issue updated")
                data-blocked=t.s("refused-blocked", "You cannot report issues on this build.")
                data-banned=t.s("refused-banned", "You cannot report issues right now.")
                data-daily-cap=t.s("refused-daily-cap", "You have reported the most issues allowed on this build today. Try again tomorrow.")
                data-closed=t.s("refused-closed", "This issue is no longer open, so it cannot be edited.")
                data-invalid=t.s("refused-invalid", "Check the fields and try again.")
                data-failed=t.s("send-failed", "Could not save the issue.")
            >
                <label>
                    <span>{t.s("field-title", "Title")}</span>
                    <input data-slot="input" name="title" dir="auto" maxlength="120" />
                </label>
                <label>
                    <span>{t.s("field-body", "What happened")}</span>
                    <textarea data-slot="textarea" name="body" dir="auto" rows="4" maxlength="4000"></textarea>
                </label>
                <label>
                    <span>{t.s("field-steps", "Steps to reproduce (optional)")}</span>
                    <textarea data-slot="textarea" name="steps" dir="auto" rows="3" maxlength="2000"></textarea>
                </label>
                {versions}
                <label>
                    <span>{t.s("field-platform", "Platform")}</span>
                    <select data-slot="select" name="platform">
                        {["desktop", "phone", "tablet"].map(|p| view! { <option value=p>{platform_word(t, p)}</option> }).collect_view()}
                    </select>
                </label>
                <p class="bd-error" role="alert" data-problem="" hidden=""></p>
                <div class="bd-form__foot">
                    <button type="button" data-slot="button" class=Variant::Default.class(Size::Default) data-act="dismiss">{t.s("cancel", "Cancel")}</button>
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="primary"
                        class=Variant::Default.class(Size::Default)
                        data-send=t.s("send", "Report issue")
                        data-save=t.s("save", "Save changes")
                        disabled=""
                    ></button>
                </div>
            </form>
        </template>
    }
}

/// `/api/rs/build-issues?id=&status=&sort=[&cursor=]`: the tabs and the rows again.
pub fn part_asks(address: &Address) -> Vec<String> {
    let id = segment(address.query("id").unwrap_or_default());
    let status = address.query("status").filter(|s| FILTERS.contains(s)).unwrap_or("all");
    let sort = if address.query("sort") == Some("popular") { "popular" } else { "newest" };
    let mut path = ["/api/builds/", &id, "/issues?status=", status, "&sort=", sort].concat();
    if let Some(cursor) = address.query("cursor") {
        let from: String = url::form_urlencoded::byte_serialize(cursor.as_bytes()).collect();
        path = path + "&cursor=" + &from;
    }
    vec![path]
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let list: List = answers.found(0)?;
    let filter = address.query("status").filter(|s| FILTERS.contains(s)).unwrap_or("all");
    drawn(view! {
        <section>
            {tabs(&list, filter)}
            <div data-bi-list="">{rows(&list, filter)}</div>
        </section>
    })
}
