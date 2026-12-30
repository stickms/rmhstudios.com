//! The waiting lines (`redemptions.tsx`, `speedruns.tsx`, `security-reports.tsx`, `rideshare.tsx`): what somebody is
//! waiting to hear about, with the answer at the row's end.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use super::parts::{ask, handle, hidden, hollow, send};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;

// ── Redemptions ──

#[derive(Deserialize)]
struct Redemptions {
    requests: Vec<Redemption>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Redemption {
    id: String,
    kind: String,
    amount_coins: u64,
    tier_granted: Option<String>,
    months_granted: Option<usize>,
    note: Option<String>,
    created_at: String,
    #[serde(default)]
    user: Who,
}

pub(in super::super) fn redemptions_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/redemptions".to_owned()])
}

pub(in super::super) fn redemptions(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let body = match answers.found::<Redemptions>(1) {
        None => desk::trouble(),
        Some(of) if of.requests.is_empty() => {
            hollow(t.s("redemptions-empty", "No pending redemption requests."), "", None)
        }
        Some(of) => {
            let rows = of
                .requests
                .into_iter()
                .map(|r| {
                    let to = ["/api/admin/redemptions/", &segment(&r.id)].concat();
                    let title = match r.kind.as_str() {
                        "SUB_CREDIT" => {
                            let months = r.months_granted.unwrap_or(1);
                            t.count("sub-summary", "{{months}} month of {{tier}}", "{{months}} months of {{tier}}", months)
                                .replace("{{months}}", &months.to_string())
                                .replace("{{tier}}", r.tier_granted.as_deref().unwrap_or_default())
                        }
                        "MERCH" => t.s("merch", "Merch redemption").to_owned(),
                        _ => t.s("payout", "Cash payout").to_owned(),
                    };
                    let (action, said) = if r.kind == "SUB_CREDIT" {
                        ("approve", t.s("grant", "Grant credit"))
                    } else {
                        ("fulfill", t.s("fulfill", "Mark fulfilled"))
                    };
                    view! {
                        <li>
                            <b class="ad-figure">{desk::num(r.amount_coins)}</b>
                            <div class="dk-rows__what">
                                <p><b>{title}</b></p>
                                <p class="dk-line dk-note">
                                    <bdi>"@" {handle(&r.user)}</bdi>
                                    {desk::when(&r.created_at)}
                                </p>
                                {r.note.filter(|n| !n.is_empty()).map(|n| view! { <p class="dk-quote" dir="auto">{n}</p> })}
                            </div>
                            <div class="dk-rows__do">
                                {Act::post(said, to.clone())
                                    .body(json!({ "action": action }))
                                    .done(t.s("done", "Done"))
                                    .view()}
                                {Act::post(t.s("decline", "Decline & refund"), to)
                                    .body(json!({ "action": "reject" }))
                                    .done(t.s("rejected", "Declined and refunded"))
                                    .danger()
                                    .view()}
                            </div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/redemptions").title(t.s("redemptions-title", "Redemption Queue"));
    desk::page(address, answers, frame, body)
}

// ── Speedruns ──

#[derive(Deserialize)]
struct Runs {
    rows: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: String,
    replay_id: String,
    game_title: String,
    category_name: String,
    version: serde_json::Value,
    metric: String,
    tier: String,
    time_ms: i64,
    score: Option<i64>,
    status: String,
    note: Option<String>,
    created_at: String,
    reviewed_at: Option<String>,
    decided_by: Option<Who>,
    #[serde(default)]
    runner: Who,
}

/// `formatRunTime`.
fn run_time(ms: i64) -> String {
    let ms = ms.max(0);
    let (hours, minutes, seconds, thousandths) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
    let body = format!("{minutes:02}:{seconds:02}.{thousandths:03}");
    if hours > 0 { format!("{hours}:{body}") } else { body }
}

fn decided(address: &Address) -> bool {
    address.query("view") == Some("decided")
}

pub(in super::super) fn speedruns_asks(address: &Address) -> Vec<String> {
    let view = if decided(address) { "decided" } else { "pending" };
    desk::asks([href("/api/speedrun/queue", &[("view", Some(view))])])
}

pub(in super::super) fn speedruns(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("speedrun-queue");
    let past = decided(address);
    let tabs = desk::tabs(
        t.s("tabs-label", "Speedrun lists"),
        "/admin/speedruns",
        "view",
        if past { "decided" } else { "pending" },
        vec![
            ("pending", t.s("tab-pending", "Waiting").to_owned(), None),
            ("decided", t.s("tab-decided", "Recently decided").to_owned(), None),
        ],
    );
    let body = match answers.found::<Runs>(1) {
        None => desk::trouble(),
        Some(of) if of.rows.is_empty() => {
            if past {
                hollow(
                    t.s("empty-decided-title", "No verdicts yet"),
                    t.s("empty-decided-description", "Verdicts you and other admins give are listed here."),
                    None,
                )
            } else {
                hollow(
                    t.s("empty-pending-title", "Nothing is waiting"),
                    t.s("empty-pending-description", "Runs that automation cannot settle appear here, oldest first."),
                    None,
                )
            }
        }
        Some(of) => {
            let rows = of.rows.into_iter().map(|r| run(r, past)).collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/speedruns").title(t.s("page-title", "Speedrun review"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn run(r: Run, past: bool) -> impl IntoView + use<> {
    let t = use_t("speedrun-queue");
    let time = run_time(r.time_ms);
    let result = match r.score {
        Some(score) if r.metric == "score" => {
            t.with("row-score", "{{score}} points in {{time}}", &[("score", &score), ("time", &time)]).into_owned()
        }
        _ => time,
    };
    let version = r.version.as_str().map_or_else(|| r.version.to_string(), str::to_owned);
    let tier = match r.tier.as_str() {
        "deterministic" => t.s("tier-deterministic", "Re-simulated"),
        "consistency" => t.s("tier-consistency", "Checked for consistency"),
        _ => t.s("tier-manual", "Manual only"),
    };
    let form = |said: &'static str,
                title: &'static str,
                label: &'static str,
                button: &'static str,
                required: bool,
                danger: bool,
                fixed: Vec<(&'static str, String)>,
                done: &'static str| {
        let fixed = fixed.into_iter().map(|(n, v)| hidden(n, v)).collect_view();
        ask(
            said,
            danger,
            view! {
                <form class="dk-form" data-send="POST" data-to="/api/speedrun/queue" data-said=done data-again="">
                    <p><b>{title}</b></p>
                    {fixed}
                    <label class="dk-field">
                        <span>{label}</span>
                        <textarea name="reason" rows="2" maxlength="200" required=required></textarea>
                    </label>
                    {send(button, danger)}
                </form>
            },
        )
    };
    let id = r.id.clone();
    let act = if past {
        let fixed = vec![("action", "reopen".to_owned()), ("entryId", id), ("from", r.status.clone())];
        form(
            t.s("reopen", "Reopen"),
            t.s("reopen-title", "Reopen this run"),
            t.s("reopen-label", "Why is it being reopened?"),
            t.s("reopen-action", "Reopen run"),
            true,
            false,
            fixed,
            t.s("reopened", "The run is back in the queue."),
        )
    } else {
        let fixed = |status: &str| {
            vec![("action", "review".to_owned()), ("entryId", r.id.clone()), ("status", status.to_owned())]
        };
        view! {
            {form(
                t.s("verify", "Verify"),
                t.s("verify-title", "Verify this run"),
                t.s("verify-label", "Note (optional)"),
                t.s("verify-action", "Verify run"),
                false,
                false,
                fixed("verified"),
                t.s("verified", "Run verified. It is on the board."),
            )}
            {form(
                t.s("reject", "Reject"),
                t.s("reject-title", "Reject this run"),
                t.s("reject-label", "Reason (the runner will read it)"),
                t.s("reject-action", "Reject run"),
                true,
                true,
                fixed("rejected"),
                t.s("rejected", "Run rejected. The runner was told why."),
            )}
        }
        .into_any()
    };
    let verdict = past.then(|| {
        let outcome = if r.status == "verified" {
            desk::badge(t.s("decided-verified", "Verified"), Tone::Good)
        } else {
            desk::badge(t.s("decided-rejected", "Rejected"), Tone::Bad)
        };
        let by = r.decided_by.as_ref().and_then(|w| w.name.clone()).map_or_else(
            || t.s("decided-by-unknown", "by an admin").to_owned(),
            |name| t.with("decided-by", "by {{name}}", &[("name", &name)]).into_owned(),
        );
        view! {
            <p class="dk-line dk-note">
                {outcome}
                <span dir="auto">{by}</span>
                {r.reviewed_at.as_deref().map(desk::when)}
            </p>
        }
    });
    let runner = r.runner.name.clone().or_else(|| r.runner.handle.clone()).or_else(|| r.runner.id.clone());
    let watch = localized(&["/replays/", &segment(&r.replay_id)].concat());
    view! {
        <li>
            <b class="ad-figure"><bdi>{result}</bdi></b>
            <div class="dk-rows__what">
                <p>
                    <b>
                        {t
                            .with(
                                "row-title",
                                "{{game}}: {{category}}",
                                &[("game", &r.game_title), ("category", &r.category_name)],
                            )
                            .into_owned()}
                    </b>
                </p>
                <p class="dk-line dk-note">
                    <span dir="auto">
                        {t.with("row-runner", "by {{name}}", &[("name", &runner.unwrap_or_default())]).into_owned()}
                    </span>
                    <span>{t.with("row-version", "version {{version}}", &[("version", &version)]).into_owned()}</span>
                    <span>{tier}</span>
                    {desk::when(&r.created_at)}
                </p>
                {r.note.filter(|n| !n.is_empty()).map(|n| view! { <p class="dk-quote" dir="auto">{n}</p> })}
                {verdict}
            </div>
            <div class="dk-rows__do">
                <a class="dk-btn dk-btn--quiet" href=watch>{t.s("watch-replay", "Watch replay")}</a>
                {act}
            </div>
        </li>
    }
}

// ── Security reports ──

/// `SECURITY_REPORT_STATUSES` and `SECURITY_STATUS_LABELS`, which React shows in English too.
const STATUSES: &[(&str, &str)] = &[
    ("NEW", "New"),
    ("TRIAGING", "Triaging"),
    ("ACCEPTED", "Accepted"),
    ("RESOLVED", "Resolved"),
    ("DUPLICATE", "Duplicate"),
    ("NOT_APPLICABLE", "Not applicable"),
];

/// `SECURITY_CATEGORIES` (`lib/security-report-schema.ts`).
const CATEGORIES: &[(&str, &str)] = &[
    ("RCE", "Remote code execution"),
    ("AUTH_BYPASS", "Authentication bypass / account takeover"),
    ("ACCESS_CONTROL", "Broken access control / IDOR"),
    ("SSRF", "Server-side request forgery (SSRF)"),
    ("INJECTION", "Injection (SQL / command)"),
    ("XSS", "Cross-site scripting (XSS)"),
    ("PAYMENTS", "Payment / entitlement manipulation"),
    ("DATA_EXPOSURE", "Sensitive data / secret exposure"),
    ("CSRF", "Cross-site request forgery (CSRF)"),
    ("OPEN_REDIRECT", "Open redirect / phishing"),
    ("OTHER", "Something else"),
];

#[derive(Deserialize)]
struct Reports {
    items: Vec<Report>,
    #[serde(default)]
    counts: std::collections::HashMap<String, u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    title: String,
    category: String,
    severity: String,
    affected_area: Option<String>,
    description: String,
    reporter_name: Option<String>,
    reporter_email: Option<String>,
    status: String,
    admin_notes: Option<String>,
    user_id: Option<String>,
    created_at: String,
}

fn status_of(address: &Address) -> &'static str {
    let asked = address.query("status").unwrap_or_default();
    STATUSES.iter().map(|s| s.0).find(|s| *s == asked).unwrap_or("NEW")
}

pub(in super::super) fn security_asks(address: &Address) -> Vec<String> {
    desk::asks([href("/api/admin/security-reports", &[("status", Some(status_of(address)))])])
}

pub(in super::super) fn security(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let status = status_of(address);
    let found = answers.found::<Reports>(1);
    let tabs = desk::tabs(
        t.s("security-reports", "Security reports"),
        "/admin/security-reports",
        "status",
        status,
        STATUSES
            .iter()
            .map(|(id, said)| (*id, (*said).to_owned(), found.as_ref().and_then(|f| f.counts.get(*id).copied())))
            .collect(),
    );
    let body = match found {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => {
            hollow(t.s("security-queue-empty", "Nothing here. This queue is clear."), "", None)
        }
        Some(mut of) => {
            let rank = |severity: &str| ["critical", "high", "medium", "low"].iter().position(|s| *s == severity);
            of.items.sort_by_key(|r| rank(&r.severity).unwrap_or(9));
            let rows = of.items.into_iter().map(report).collect_view();
            view! { <ul class="dk-rows" data-more="">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/security-reports").title(t.s("security-reports-title", "Security Reports"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn report(r: Report) -> impl IntoView + use<> {
    let t = use_t("admin");
    const TO: &str = "/api/admin/security-reports";
    let category = CATEGORIES.iter().find(|c| c.0 == r.category).map_or(r.category.clone(), |c| c.1.to_owned());
    let tone = if matches!(r.severity.as_str(), "critical" | "high") { Tone::Bad } else { Tone::Warn };
    let from = (r.reporter_name.is_some() || r.reporter_email.is_some() || r.user_id.is_some()).then(|| {
        let name = r.reporter_name.clone().filter(|n| !n.is_empty());
        let mail = r.reporter_email.clone().filter(|m| !m.is_empty());
        view! {
            <p class="dk-line">
                <span class="dk-note">{t.s("reporter-label", "Reporter:")}</span>
                <span dir="auto">{name.unwrap_or_else(|| t.s("anonymous", "Anonymous").to_owned())}</span>
                {mail.map(|m| view! { <a href=format!("mailto:{m}")>{m.clone()}</a> })}
                {r.user_id.is_some().then(|| view! { <span class="dk-note">{t.s("signed-in-user", "signed-in user")}</span> })}
            </p>
        }
    });
    let options = STATUSES.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    {desk::badge(r.severity.clone(), tone)}
                    {desk::badge(category, Tone::Plain)}
                    {desk::when(&r.created_at)}
                </p>
                <h2 class="ad-title" dir="auto">{r.title}</h2>
                {r
                    .affected_area
                    .filter(|a| !a.is_empty())
                    .map(|a| {
                        view! { <p><span class="dk-note">{t.s("affected-label", "Affected:")}</span> " " {a}</p> }
                    })}
                <p class="ad-pre" dir="auto">{r.description}</p>
                {from}
                <form class="ad-inline" data-send="POST" data-to=TO data-said=t.s("notes-saved", "Notes saved")>
                    {hidden("id", r.id.clone())}
                    <textarea
                        name="adminNotes"
                        rows="2"
                        maxlength="4000"
                        data-empty=""
                        aria-label=t.s("field-triage-notes", "Triage notes")
                        placeholder=t.s("triage-notes-placeholder", "Internal triage notes…")
                    >
                        {r.admin_notes.unwrap_or_default()}
                    </textarea>
                    <button type="submit" class="dk-btn">{t.s("save-notes", "Save notes")}</button>
                </form>
            </div>
            <div class="dk-rows__do">
                <form data-send="POST" data-to=TO data-said=t.s("desk-done", "Done") data-again="">
                    {hidden("id", r.id.clone())}
                    <label class="dk-field">
                        <span>{t.s("status-label", "Status")}</span>
                        <span data-autosend="">{desk::select("status", &r.status, options)}</span>
                    </label>
                </form>
                {Act::post(t.s("delete-report", "Delete report"), TO)
                    .body(json!({ "id": r.id, "delete": true }))
                    .ask(
                        t.s("delete-report-confirm", "Delete this report permanently?"),
                        t.s("cannot-be-undone", "This cannot be undone."),
                    )
                    .done(t.s("report-deleted", "Report deleted"))
                    .danger()
                    .view()}
            </div>
        </li>
    }
}

// ── Rideshare ──

#[derive(Deserialize)]
struct Applications {
    items: Vec<Application>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Application {
    id: String,
    status: String,
    #[serde(default)]
    user: Who,
    vehicle_make: String,
    vehicle_model: String,
    vehicle_year: i64,
    vehicle_color: String,
    license_plate: String,
    vehicle_class: String,
    seats: i64,
    license_number: Option<String>,
    rejection_reason: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
struct Rides {
    rides: Vec<Ride>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ride {
    ride_class: String,
    status: String,
    pickup_label: String,
    dropoff_label: String,
    distance_meters: Option<f64>,
    estimated_fare_cents: Option<i64>,
    scheduled_for: Option<String>,
    requested_at: String,
    rider: Option<Who>,
    driver: Option<Who>,
}

/// The names of `RIDE_CLASSES` (`lib/rideshare/classes.ts`).
fn class_name(id: &str) -> String {
    match id {
        "RMH_X" => "RMH-X",
        "RMH_BIKE" => "RMH-Bike",
        "RMH_XL" => "RMH-XL",
        "RMH_COMFORT" => "RMH-Comfort",
        "RMH_GREEN" => "RMH-Green",
        "RMH_BLACK" => "RMH-Black",
        "RMH_HELI" => "RMH-Heli",
        _ => id,
    }
    .to_owned()
}

fn rides_view(address: &Address) -> bool {
    address.query("view") == Some("rides")
}

fn application_status(address: &Address) -> &'static str {
    match address.query("status") {
        Some("APPROVED") => "APPROVED",
        Some("REJECTED") => "REJECTED",
        _ => "PENDING",
    }
}

const RIDE_STATUSES: [&str; 6] = ["REQUESTED", "SCHEDULED", "ACCEPTED", "IN_PROGRESS", "COMPLETED", "CANCELLED"];

fn ride_status(status: &str) -> &'static str {
    let t = use_t("admin");
    match status {
        "SCHEDULED" => t.s("ride-status-scheduled", "Scheduled"),
        "REQUESTED" => t.s("ride-status-requested", "Awaiting driver"),
        "ACCEPTED" => t.s("ride-status-accepted", "Accepted"),
        "IN_PROGRESS" => t.s("ride-status-in-progress", "In progress"),
        "COMPLETED" => t.s("ride-status-completed", "Completed"),
        _ => t.s("ride-status-cancelled", "Cancelled"),
    }
}

pub(in super::super) fn rideshare_asks(address: &Address) -> Vec<String> {
    desk::asks([if rides_view(address) {
        let status = address.query("status").filter(|s| RIDE_STATUSES.contains(s));
        let q = address.query("q").map(str::trim).filter(|q| !q.is_empty());
        href("/api/admin/rideshare/rides", &[("status", status), ("q", q)])
    } else {
        href("/api/admin/rideshare/applications", &[("status", Some(application_status(address)))])
    }])
}

pub(in super::super) fn rideshare(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let rides = rides_view(address);
    let title = t.s("rideshare-title", "Rideshare Applications");
    let views = desk::tabs(
        title,
        "/admin/rideshare",
        "view",
        if rides { "rides" } else { "applications" },
        vec![
            ("applications", t.s("view-driver-applications", "Driver applications").to_owned(), None),
            ("rides", t.s("view-ride-history", "Ride history").to_owned(), None),
        ],
    );
    let body = if rides { history(address, answers) } else { applications(address, answers) };
    let frame = Frame::of("/admin/rideshare").title(title);
    desk::page(address, answers, frame, view! { {views} {body} })
}

fn applications(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("admin");
    let status = application_status(address);
    let said = |s: &str| match s {
        "APPROVED" => t.s("app-status-approved", "Approved"),
        "REJECTED" => t.s("app-status-rejected", "Rejected"),
        _ => t.s("app-status-pending", "Pending"),
    };
    let tabs = desk::tabs(
        t.s("application-status", "Application status"),
        "/admin/rideshare",
        "status",
        status,
        ["PENDING", "APPROVED", "REJECTED"].map(|s| (s, said(s).to_owned(), None)).to_vec(),
    );
    let list = match answers.found::<Applications>(1) {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => hollow(
            t.with("no-applications", "No {{status}} applications.", &[("status", &said(status).to_lowercase())]),
            "",
            None,
        ),
        Some(of) => {
            let rows = of.items.into_iter().map(application).collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    view! { {tabs} {list} }.into_any()
}

fn application(a: Application) -> impl IntoView + use<> {
    let t = use_t("admin");
    const TO: &str = "/api/admin/rideshare/applications";
    let facts = [
        (t.s("vehicle-label", "Vehicle"), format!("{} {} {}", a.vehicle_color, a.vehicle_make, a.vehicle_model)),
        (t.s("year-label", "Year"), a.vehicle_year.to_string()),
        (t.s("plate-label", "Plate"), a.license_plate),
        (t.s("class-label", "Class"), class_name(&a.vehicle_class)),
        (t.s("seats-label", "Seats"), a.seats.to_string()),
        (
            t.s("license-number-label", "License #"),
            a.license_number.filter(|n| !n.is_empty()).unwrap_or_else(|| "-".to_owned()),
        ),
    ]
    .into_iter()
    .map(|(label, value)| view! { <div><dt>{label}</dt><dd dir="auto">{value}</dd></div> })
    .collect_view();
    let decide = (a.status == "PENDING").then(|| {
        view! {
            <div class="dk-rows__do">
                {Act::new(t.s("approve", "Approve"), "PATCH", TO)
                    .body(json!({ "id": a.id, "action": "approve" }))
                    .done(t.s("driver-approved", "Driver approved."))
                    .view()}
                {ask(
                    t.s("reject", "Reject"),
                    true,
                    view! {
                        <form
                            class="dk-form"
                            data-send="PATCH"
                            data-to=TO
                            data-said=t.s("application-rejected", "Application rejected.")
                        >
                            {hidden("id", a.id.clone())}
                            {hidden("action", "reject")}
                            <textarea
                                name="rejectionReason"
                                rows="2"
                                maxlength="500"
                                aria-label=t.s("field-rejection-reason", "Reason for rejection")
                                placeholder=t
                                    .s("rejection-reason-placeholder", "Reason for rejection (shared with the applicant)")
                            ></textarea>
                            {send(t.s("confirm-reject", "Confirm reject"), true)}
                        </form>
                    },
                )}
            </div>
        }
    });
    let why = a.rejection_reason.filter(|r| a.status == "REJECTED" && !r.is_empty());
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">{desk::who(&a.user)} {desk::when(&a.created_at)}</p>
                <dl class="ad-facts">{facts}</dl>
                {why
                    .map(|why| {
                        view! {
                            <p class="dk-quote" dir="auto">
                                {t.with("rejection-reason", "Reason: {{reason}}", &[("reason", &why)]).into_owned()}
                            </p>
                        }
                    })}
            </div>
            {decide}
        </li>
    }
}

fn history(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("admin");
    let status = address.query("status").filter(|s| RIDE_STATUSES.contains(s)).unwrap_or_default();
    let q = address.query("q").unwrap_or_default().to_owned();
    let mut options = vec![(String::new(), t.s("status-all", "All").to_owned())];
    options.extend(RIDE_STATUSES.iter().map(|s| ((*s).to_owned(), ride_status(s).to_owned())));
    let filters = desk::filters(
        "/admin/rideshare",
        vec![("view", "rides".to_owned())],
        view! {
            {desk::field(
                t.s("ride-search-label", "Search rides"),
                view! {
                    <input
                        type="search"
                        name="q"
                        value=q
                        placeholder=t.s("ride-search-placeholder", "Search rider, driver, or address…")
                    />
                },
            )}
            {desk::field(t.s("ride-status-filter", "Filter rides by status"), desk::select("status", status, options))}
        },
    );
    let list = match answers.found::<Rides>(1) {
        None => desk::trouble(),
        Some(of) if of.rides.is_empty() => hollow(t.s("no-rides-found", "No rides found."), "", None),
        Some(of) => {
            let rows = of
                .rides
                .into_iter()
                .map(|r| {
                    let distance = r.distance_meters.map(|m| {
                        if m < 1000.0 {
                            format!("{m:.0} m")
                        } else if m < 10_000.0 {
                            format!("{:.1} km", m / 1000.0)
                        } else {
                            format!("{:.0} km", m / 1000.0)
                        }
                    });
                    let fare = r.estimated_fare_cents.map(|c| {
                        format!("${}.{:02} {}", c / 100, c % 100, t.s("estimated-abbr", "est."))
                    });
                    let driver = match &r.driver {
                        Some(d) => t
                            .with(
                                "driver-name",
                                "Driver: {{name}}",
                                &[("name", &d.name.clone().unwrap_or_else(|| t.s("unknown", "Unknown").to_owned()))],
                            )
                            .into_owned(),
                        None => t.s("no-driver-matched", "No driver matched").to_owned(),
                    };
                    let rider = match &r.rider {
                        Some(rider) => desk::who(rider),
                        None => view! { <span>{t.s("unknown-rider", "Unknown rider")}</span> }.into_any(),
                    };
                    let tone = match r.status.as_str() {
                        "COMPLETED" => Tone::Good,
                        "REQUESTED" => Tone::Warn,
                        _ => Tone::Plain,
                    };
                    let when = r.scheduled_for.as_deref().unwrap_or(&r.requested_at).to_owned();
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p class="dk-line">
                                    {rider}
                                    {desk::badge(ride_status(&r.status), tone)}
                                    <span class="dk-note">{class_name(&r.ride_class)}</span>
                                </p>
                                <p class="ad-way" dir="auto"><span>{r.pickup_label}</span><span>{r.dropoff_label}</span></p>
                                <p class="dk-line dk-note">
                                    {distance.map(|d| view! { <span>{d}</span> })}
                                    {fare.map(|f| view! { <span>{f}</span> })}
                                    <span dir="auto">{driver}</span>
                                    {desk::when(&when)}
                                </p>
                            </div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    view! { {filters} {list} }.into_any()
}
