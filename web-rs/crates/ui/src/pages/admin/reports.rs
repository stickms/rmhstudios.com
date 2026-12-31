//! /admin/reports (`reports.tsx`, `components/admin/reports/`): the moderation queue, grouped by what was reported or
//! report by report. The view is the address: `?status=&reasons=A,B&type=&min=&sort=&flat=true&pages=2`, and `?imp=` an
//! impersonation group whose two accounts are laid side by side (`&of=` its report ids). Decisions on groups, the saved
//! responses and the member's strikes and bans are `browser/admin_queues.rs` and the desk's forms.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use crate::address::{Address, href, segment};
use crate::i18n::{T, use_t};
use crate::link::localized;

const PATH: &str = "/admin/reports";
const STATUSES: [(&str, &str, &str); 4] = [
    ("PENDING", "status-pending", "Pending"),
    ("REVIEWING", "status-reviewing", "Reviewing"),
    ("RESOLVED", "status-resolved", "Resolved"),
    ("DISMISSED", "status-dismissed", "Dismissed"),
];
const REASONS: [(&str, &str, &str); 9] = [
    ("SPAM", "reason-spam", "Spam or scam"),
    ("HARASSMENT", "reason-harassment", "Harassment or bullying"),
    ("HATE", "reason-hate", "Hate speech"),
    ("VIOLENCE", "reason-violence", "Violence or threats"),
    ("SEXUAL", "reason-sexual", "Sexual or explicit content"),
    ("SELF_HARM", "reason-self-harm", "Self-harm"),
    ("MISINFORMATION", "reason-misinformation", "Misinformation"),
    ("ILLEGAL", "reason-illegal", "Illegal content"),
    ("OTHER", "reason-other", "Something else"),
];
const SORTS: [(&str, &str, &str); 3] = [
    ("most", "sort-most", "Most reported"),
    ("oldest", "sort-oldest", "Oldest first"),
    ("newest", "sort-newest", "Newest"),
];
/// Groups per page (`GROUPS_PAGE_SIZE`), and as many pages as one view shows.
const PAGE_SIZE: usize = 25;
const MOST_PAGES: usize = 8;
/// As many groups as one decision takes (`MAX_DECIDE_GROUPS`).
const MOST_GROUPS: usize = 50;
const TYPES: &[&str] = &[
    "rmhark",
    "comment",
    "user",
    "build",
    "dm",
    "song",
    "stamp",
    "webring",
    "ladder-interview",
    "music-score",
    "music-share",
    "music-song",
    "jam-feedback",
    "build-comment",
    "build-issue",
    "lights-out-board",
    "studio-share",
    "connections-grid",
    "study-deck",
    "persona",
    "home-listing",
    "tube-chat",
    "ride",
    "rmhbox-pack",
    "song-comment",
    "game-review",
    "game-guide",
    "game-thread",
    "game-thread-post",
    "achievement-tip",
    "impersonation",
    "tube-room",
    "tf2-hud",
    "tf2-loadout",
    "versecraft-seed",
    "deadlock-build",
    "prediction-comment",
    "guestbook-entry",
    "blog-comment",
    "bingo-set",
];
/// Kinds a moderator may take down (`REMOVABLE_REPORT_ENTITY_TYPES`).
const REMOVABLE: &[&str] = &[
    "rmhark",
    "comment",
    "stamp",
    "webring",
    "ladder-interview",
    "music-score",
    "music-share",
    "music-song",
    "jam-feedback",
    "build-comment",
    "build-issue",
    "lights-out-board",
    "studio-share",
    "connections-grid",
    "study-deck",
    "persona",
    "home-listing",
    "tube-chat",
    "rmhbox-pack",
    "dm",
    "song",
    "song-comment",
    "game-review",
    "game-guide",
    "game-thread",
    "game-thread-post",
    "achievement-tip",
    "tube-room",
    "tf2-hud",
    "tf2-loadout",
    "versecraft-seed",
    "deadlock-build",
    "prediction-comment",
    "guestbook-entry",
    "blog-comment",
    "bingo-set",
];

struct View<'a> {
    status: &'static str,
    reasons: Vec<&'static str>,
    kind: Option<&'a str>,
    min: Option<usize>,
    sort: &'static str,
    flat: bool,
    pages: usize,
}

fn view_of(address: &Address) -> View<'_> {
    let status = address.query("status");
    let reasons = address.query("reasons").unwrap_or_default();
    let sort = address.query("sort");
    View {
        status: STATUSES.iter().find(|s| status == Some(s.0)).map_or("PENDING", |s| s.0),
        reasons: REASONS.iter().filter(|r| reasons.split(',').any(|a| a == r.0)).map(|r| r.0).collect(),
        kind: address.query("type").filter(|k| TYPES.contains(k)),
        min: address.query("min").and_then(|m| m.parse().ok()).filter(|m| (2..=9999).contains(m)),
        sort: SORTS.iter().find(|s| sort == Some(s.0)).map_or("most", |s| s.0),
        flat: address.query("flat") == Some("true"),
        pages: address.query("pages").and_then(|p| p.parse().ok()).unwrap_or(1).clamp(1, MOST_PAGES),
    }
}

impl View<'_> {
    /// This view's address, or another's that differs in what `change` says.
    fn address(&self, change: impl FnOnce(&mut View<'_>)) -> String {
        let mut view = View {
            status: self.status,
            reasons: self.reasons.clone(),
            kind: self.kind,
            min: self.min,
            sort: self.sort,
            flat: self.flat,
            pages: self.pages,
        };
        change(&mut view);
        let reasons = view.reasons.join(",");
        let min = view.min.map(|m| m.to_string());
        let pages = (view.pages > 1).then(|| view.pages.to_string());
        localized(&href(
            PATH,
            &[
                ("status", (view.status != "PENDING").then_some(view.status)),
                ("reasons", (!reasons.is_empty()).then_some(reasons.as_str())),
                ("type", view.kind),
                ("min", min.as_deref()),
                ("sort", (view.sort != "most").then_some(view.sort)),
                ("flat", view.flat.then_some("true")),
                ("pages", pages.as_deref()),
            ],
        ))
    }

    fn open(&self) -> bool {
        matches!(self.status, "PENDING" | "REVIEWING")
    }
}

fn impersonation(address: &Address) -> Option<(&str, Vec<&str>)> {
    let account = address.query("imp").filter(|a| !a.is_empty())?;
    let reports = address.query("of").unwrap_or_default().split(',').filter(|r| !r.is_empty()).take(4).collect();
    Some((account, reports))
}

/// Answers: 1 the saved responses; then the queue (one, or a page of groups each); then, for `?imp=`, the claimed
/// websites and a comparison a report.
pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let view = view_of(address);
    let mut asks = vec!["/api/admin/mod-macros".to_owned()];
    if view.flat {
        asks.push(href("/api/admin/reports", &[("status", Some(view.status))]));
    } else {
        let reasons = view.reasons.join(",");
        let min = view.min.map(|m| m.to_string());
        for page in 0..view.pages {
            let cursor = (page > 0).then(|| (page * PAGE_SIZE).to_string());
            asks.push(href(
                "/api/admin/reports/groups",
                &[
                    ("status", Some(view.status)),
                    ("reasons", (!reasons.is_empty()).then_some(reasons.as_str())),
                    ("entityType", view.kind),
                    ("min", min.as_deref()),
                    ("sort", Some(view.sort)),
                    ("cursor", cursor.as_deref()),
                ],
            ));
        }
    }
    if let Some((account, reports)) = impersonation(address) {
        asks.push(href("/api/admin/reports/claims", &[("userId", Some(account))]));
        asks.extend(reports.iter().map(|id| href("/api/handles/impersonation", &[("reportId", Some(id))])));
    }
    desk::asks(asks)
}

#[derive(Deserialize)]
struct Macros {
    #[serde(default)]
    items: Vec<Macro>,
}

#[derive(Deserialize)]
struct Macro {
    id: String,
    title: String,
    body: String,
}

#[derive(Deserialize)]
struct Flat {
    items: Vec<Report>,
    #[serde(default)]
    counts: HashMap<String, u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    reason: String,
    details: Option<String>,
    entity_type: String,
    entity_id: String,
    #[serde(default)]
    withdrawn: bool,
    created_at: String,
    #[serde(default)]
    reporter: Who,
    target_user: Option<Who>,
    #[serde(default)]
    target_note_count: u64,
    dm: Option<Dm>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    groups: Vec<Group>,
    next_cursor: Option<String>,
    total_groups: usize,
    #[serde(default)]
    counts: HashMap<String, u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    entity_type: String,
    entity_id: String,
    count: usize,
    reasons: Vec<ReasonCount>,
    first_at: String,
    last_at: String,
    preview: Option<String>,
    dm: Option<Dm>,
    target_user: Option<Who>,
    #[serde(default)]
    target_note_count: u64,
    reliability: Reliability,
    reports: Vec<GroupReport>,
}

#[derive(Deserialize)]
struct ReasonCount {
    reason: String,
    count: u64,
}

#[derive(Deserialize)]
struct Reliability {
    reliable: u64,
    known: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupReport {
    id: String,
    reason: String,
    details: Option<String>,
    #[serde(default)]
    withdrawn: bool,
    created_at: String,
    #[serde(default)]
    reporter: Who,
    reporter_record: Option<Record>,
}

#[derive(Deserialize)]
struct Record {
    upheld: u64,
    decided: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dm {
    conversation: String,
    at: String,
    #[serde(default)]
    edited: bool,
    #[serde(default)]
    removed: bool,
    #[serde(default)]
    text: String,
    #[serde(default)]
    has_image: bool,
    #[serde(default)]
    image_alts: Vec<String>,
    #[serde(default)]
    versions: Vec<Version>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    content: String,
    replaced_at: String,
}

fn reason_said(reason: &str) -> String {
    let t = use_t("c-moderation");
    REASONS.iter().find(|r| r.0 == reason).map_or_else(|| reason.to_owned(), |r| t.s(r.1, r.2).to_owned())
}

/// Where the reported thing lives, when the report names enough to link to it (`entityLink`).
fn link(kind: &str, id: &str, owner: Option<&Who>) -> Option<String> {
    let handle = owner.and_then(|o| o.handle.as_deref());
    match (kind, handle) {
        ("rmhark", Some(handle)) => Some(["/u/", &segment(handle), "/post/", &segment(id)].concat()),
        ("user", Some(handle)) => Some(["/u/", &segment(handle)].concat()),
        ("build", _) => Some(["/builds/", &segment(id)].concat()),
        _ => None,
    }
}

fn view_link(to: Option<String>, said: &'static str) -> Option<AnyView> {
    to.map(|to| view! { <a href=localized(&to) target="_blank" rel="noreferrer">{said} " ↗"</a> }.into_any())
}

fn notes(user: &Who, count: u64) -> Option<AnyView> {
    if count == 0 {
        return None;
    }
    let q = user.handle.clone().or_else(|| user.name.clone()).unwrap_or_default();
    let to = localized(&href("/admin/users", &[("q", Some(&q)), ("open", user.id.as_deref())]));
    let said =
        use_t("mod-notes").count("queue-count", "{{count}} note", "{{count}} notes", count as usize).into_owned();
    Some(view! { <a href=to>{said}</a> }.into_any())
}

fn dm(view: &Dm) -> AnyView {
    let t = use_t("dm-reports");
    let kind = if view.conversation == "group" {
        t.s("conversation-group", "Group conversation")
    } else {
        t.s("conversation-direct", "Direct conversation")
    };
    let text = if view.text.trim().is_empty() { t.s("no-text", "No text").to_owned() } else { view.text.clone() };
    let image = view.has_image.then(|| {
        let alts = (!view.image_alts.is_empty()).then(|| [": ", &view.image_alts.join(" / ")].concat());
        view! { <p class="dk-note" dir="auto">{t.s("has-image", "Has an image")} {alts}</p> }
    });
    let versions = view.edited.then(|| {
        let body = if view.versions.is_empty() {
            view! { <p class="dk-note">{t.s("no-versions", "No earlier versions are kept.")}</p> }.into_any()
        } else {
            let of = view
                .versions
                .iter()
                .map(|v| {
                    view! {
                        <li>
                            <p class="dk-note">{desk::when(&v.replaced_at)}</p>
                            <p class="dk-quote" dir="auto">{v.content.clone()}</p>
                        </li>
                    }
                })
                .collect_view();
            view! { <ol>{of}</ol> }.into_any()
        };
        view! { <h3>{t.s("earlier-versions", "Edited — earlier versions")}</h3> {body} }
    });
    view! {
        <div class="rq-panel">
            <p class="dk-line dk-note">
                <span>{kind}</span>
                <span>{desk::when(&view.at)}</span>
                {view.removed.then(|| view! { <span>{t.s("removed", "Unsent or removed")}</span> })}
            </p>
            <p class="dk-quote" dir="auto">{text}</p>
            {image}
            {versions}
        </div>
    }
    .into_any()
}

/// The message to the author: a saved response can fill it, and what is written can be saved as one (`MacroField`).
fn message(macros: &[Macro], user: &Who, reason: &str, hold: String) -> AnyView {
    let t = use_t("f-safety");
    let name = user.name.clone().or_else(|| user.handle.clone()).unwrap_or_else(|| "there".to_owned());
    let reason = if reason.is_empty() { "our community guidelines".to_owned() } else { reason.to_lowercase() };
    let options = macros
        .iter()
        .map(|m| view! { <option value=m.id.clone() data-body=m.body.clone()>{m.title.clone()}</option> })
        .collect_view();
    let title = t.s("macro-title-placeholder", "Name this response");
    view! {
        <div class="rq-macro" data-macro-box="" data-user=name data-reason=reason>
            <div class="dk-line">
                <select data-macro="" aria-label=t.s("macro-pick", "Insert a saved response")>
                    <option value="">{t.s("macro-none", "Saved responses…")}</option>
                    {options}
                </select>
                <button type="button" class="dk-btn dk-btn--quiet" data-macro-delete="">
                    {t.s("macro-delete", "Delete this saved response")}
                </button>
            </div>
            <textarea
                data-hold=hold
                name="message"
                rows="2"
                maxlength="1000"
                aria-label=t.s("field-macro-message", "Message to the author")
                placeholder=t.s(
                    "macro-message-placeholder",
                    "Optional message to the author. Use {{user}} and {{reason}} in saved responses.",
                )
            ></textarea>
            <details>
                <summary>{t.s("macro-save-as", "Save as a macro")}</summary>
                <div class="dk-line">
                    <input data-macro-title="" maxlength="80" placeholder=title aria-label=title />
                    <button type="button" class="dk-btn" data-macro-save="">{t.s("macro-save", "Save")}</button>
                </div>
            </details>
        </div>
    }
    .into_any()
}

/// "Strike author" and "Ban author", each a small form that opens where it is pressed.
fn sanctions(user: &Who) -> AnyView {
    let t = use_t("admin");
    let Some(id) = user.id.as_deref() else { return ().into_any() };
    let of = ["/api/admin/users/", &segment(id)].concat();
    let strike = [&of, "/strike"].concat();
    let ban = [&of, "/ban"].concat();
    view! {
        <details class="rq-sanction">
            <summary class="dk-btn">{t.s("strike-author", "Strike author")}</summary>
            <form class="rq-add" data-send="POST" data-to=strike data-then="close" data-said=t.s("strike-issued", "Strike issued")>
                <input
                    name="reason"
                    required=""
                    maxlength="500"
                    aria-label=t.s("strike-reason-prompt", "Strike reason:")
                    placeholder=t.s("strike-reason-prompt", "Strike reason:")
                />
                <button type="submit" class="dk-btn">{t.s("desk-yes", "Confirm")}</button>
            </form>
        </details>
        <details class="rq-sanction">
            <summary class="dk-btn dk-btn--danger">{t.s("ban-author", "Ban author")}</summary>
            <form class="rq-add" data-send="POST" data-to=ban data-then="close" data-said=t.s("user-banned", "User banned")>
                <input
                    name="reason"
                    required=""
                    maxlength="500"
                    aria-label=t.s("ban-reason-prompt", "Ban reason:")
                    placeholder=t.s("ban-reason-prompt", "Ban reason:")
                />
                <input
                    type="number"
                    name="durationDays"
                    data-null=""
                    min="1"
                    max="3650"
                    step="1"
                    aria-label=t.s("ban-length-prompt", "Ban length in days (blank = permanent):")
                    placeholder=t.s("ban-length-prompt", "Ban length in days (blank = permanent):")
                />
                <button type="submit" class="dk-btn dk-btn--danger">{t.s("ban-confirm", "Ban")}</button>
            </form>
        </details>
    }
    .into_any()
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let triage = use_t("report-triage");
    let view = view_of(address);
    let macros = answers.found::<Macros>(1).map(|m| m.items).unwrap_or_default();
    let mut counts = HashMap::new();
    let failed = || desk::empty(triage.s("load-failed", "The queue could not be loaded."));
    let empty = || desk::empty(triage.s("empty", "Nothing here. The queue is clear."));
    let queued = if view.flat { 1 } else { view.pages };
    let queue = if view.flat {
        match answers.found::<Flat>(2) {
            None => failed(),
            Some(flat) => {
                counts = flat.counts;
                if flat.items.is_empty() {
                    empty()
                } else {
                    let rows = flat.items.into_iter().map(|r| report(&view, &macros, r)).collect_view();
                    view! { <ul class="dk-rows" data-stale="">{rows}</ul> }.into_any()
                }
            }
        }
    } else {
        let pages: Vec<Option<Page>> = (0..view.pages).map(|i| answers.found::<Page>(2 + i)).collect();
        match pages.first() {
            Some(Some(_)) => {
                let (mut groups, mut total, mut next, mut lost) = (Vec::new(), 0, None, false);
                for page in pages {
                    match page {
                        Some(page) => {
                            counts = page.counts;
                            total = page.total_groups;
                            next = page.next_cursor;
                            groups.extend(page.groups);
                        }
                        None => lost = true,
                    }
                }
                if groups.is_empty() {
                    empty()
                } else {
                    let total = triage.count("group-total", "{{count}} group", "{{count}} groups", total).into_owned();
                    let rows =
                        groups.iter().map(|g| group(address, &view, &macros, g, answers, 2 + queued)).collect_view();
                    let bulk = view.open().then(bulk);
                    let more = (next.is_some() && view.pages < MOST_PAGES).then(|| {
                        let to = view.address(|v| v.pages += 1);
                        view! { <a class="dk-btn" href=to>{triage.s("load-more", "Load more groups")}</a> }
                    });
                    let lost = lost.then(failed);
                    view! {
                        <div data-bulk="" data-bulk-max=MOST_GROUPS.to_string()>
                            {bulk}
                            <p class="dk-note">{total}</p>
                            <ul class="dk-rows">{rows}</ul>
                            {more}
                            {lost}
                        </div>
                    }
                    .into_any()
                }
            }
            _ => failed(),
        }
    };
    let tabs = {
        let links = STATUSES
            .iter()
            .map(|(value, key, english)| {
                let to = view.address(|v| {
                    v.status = value;
                    v.pages = 1;
                });
                let count = counts.get(*value).copied().filter(|n| *n > 0);
                view! {
                    <a href=to aria-current=(*value == view.status).then_some("page")>
                        <span>{t.s(key, english)}</span>
                        {count.map(|n| view! { <b class="dk-count">{desk::num(n)}</b> })}
                    </a>
                }
            })
            .collect_view();
        view! { <nav class="dk-tabs" aria-label=t.s("moderation-queue", "Moderation queue")>{links}</nav> }
    };
    let filters = filters(&view);
    let words = words();
    let frame = Frame::of(PATH).title(t.s("moderation-queue-title", "Moderation Queue"));
    desk::page(address, answers, frame, view! { {tabs} {filters} <div data-rq="">{queue}</div> {words} })
}

/// Every plural form of a counted phrase, for the script to pick from: it knows the number, not the words.
fn forms(t: T, key: &str, one: &'static str, other: &'static str) -> String {
    let said: serde_json::Map<String, serde_json::Value> = ["zero", "one", "two", "few", "many", "other"]
        .into_iter()
        .map(|form| {
            let english = if form == "one" { one } else { other };
            let own = t.own(&format!("{key}_{form}")).or_else(|| t.own(&format!("{key}_other")));
            (form.to_owned(), own.unwrap_or(english).into())
        })
        .collect();
    serde_json::Value::Object(said).to_string()
}

/// A translated sentence with a view in each of its `{{name}}` places.
fn placed(said: &str, mut views: Vec<(&str, AnyView)>) -> AnyView {
    let mut parts = said.split("{{");
    let mut out = vec![parts.next().unwrap_or_default().to_owned().into_any()];
    for part in parts {
        let (name, rest) = part.split_once("}}").unwrap_or(("", part));
        if let Some(at) = views.iter().position(|v| v.0 == name) {
            out.push(views.swap_remove(at).1);
        }
        out.push(rest.to_owned().into_any());
    }
    out.collect_view().into_any()
}

/// What the script says about a decision on groups.
fn words() -> AnyView {
    let t = use_t("report-triage");
    view! {
        <span
            hidden=""
            data-rq-words=""
            data-resolve-title=forms(t, "confirm-resolve-title", "Resolve {{count}} report?", "Resolve {{count}} reports?")
            data-dismiss-title=forms(t, "confirm-dismiss-title", "Dismiss {{count}} report?", "Dismiss {{count}} reports?")
            data-about=forms(
                t,
                "confirm-description",
                "Every open report on this target is decided, and each reporter is told the outcome.",
                "Every open report on these {{count}} targets is decided, and each reporter is told the outcome.",
            )
            data-song=use_t("slice-reports").s("confirm-song-final", "This deletes the song's audio. It cannot be undone.")
            data-resolve=t.s("resolve", "Resolve")
            data-dismiss=t.s("dismiss", "Dismiss")
            data-remove=t.s("resolve-and-remove", "Resolve and remove content")
            data-decided=forms(t, "decided", "{{count}} report decided", "{{count}} reports decided")
            data-skipped=forms(
                t,
                "skipped",
                "{{count}} report was already decided by someone else",
                "{{count}} reports were already decided by someone else",
            )
            data-takedown=t.s("takedown-failed", "The content could not be removed; its reports stay open.")
            data-failed=t.s("decide-failed", "The decision failed. Nothing was changed.")
            data-macro-failed=use_t("f-safety").s("macro-save-failed", "Couldn't save the macro")
        ></span>
    }
    .into_any()
}

fn filters(view: &View<'_>) -> AnyView {
    let t = use_t("report-triage");
    let chips = (!view.flat).then(|| {
        let chips = REASONS
            .iter()
            .map(|(value, key, english)| {
                let on = view.reasons.contains(value);
                let to = view.address(|v| {
                    v.pages = 1;
                    if on {
                        v.reasons.retain(|r| r != value);
                    } else {
                        v.reasons.push(value);
                    }
                });
                view! {
                    <a class="dk-btn rq-chip" href=to aria-pressed=on.to_string() role="button">
                        <span aria-hidden="true">{if on { "✓ " } else { "" }}</span>
                        {use_t("c-moderation").s(key, english)}
                    </a>
                }
            })
            .collect_view();
        view! { <div class="dk-line" role="group" aria-label=t.s("filter-reasons", "Reason")>{chips}</div> }
    });
    let fields = (!view.flat).then(|| {
        let mut kinds = vec![(String::new(), t.s("type-all", "All kinds").to_owned())];
        kinds.extend(TYPES.iter().map(|k| (k.to_string(), k.to_string())));
        let sorts = SORTS.iter().map(|(v, key, english)| (v.to_string(), t.s(key, english).to_owned())).collect();
        view! {
            {desk::field(t.s("filter-type", "Kind"), desk::select("type", view.kind.unwrap_or_default(), kinds))}
            {desk::field(
                t.s("filter-min", "At least this many reports"),
                view! {
                    <input
                        type="number"
                        name="min"
                        min="1"
                        max="9999"
                        value=view.min.map(|m| m.to_string()).unwrap_or_default()
                    />
                },
            )}
            {desk::field(t.s("filter-sort", "Order"), desk::select("sort", view.sort, sorts))}
        }
    });
    let keep = view! {
        {(view.status != "PENDING").then(|| view! { <input type="hidden" name="status" value=view.status /> })}
        {(!view.reasons.is_empty())
            .then(|| view! { <input type="hidden" name="reasons" value=view.reasons.join(",") /> })}
    };
    view! {
        {chips}
        <form class="dk-filters" method="get" action=localized(PATH) data-auto="">
            {keep}
            {fields}
            <label class="dk-check">
                <input type="checkbox" role="switch" name="flat" value="true" checked=view.flat />
                <span>{t.s("ungrouped", "Show each report")}</span>
            </label>
            <noscript><button type="submit" class="dk-btn">{use_t("admin").s("desk-apply", "Show")}</button></noscript>
        </form>
    }
    .into_any()
}

fn bulk() -> AnyView {
    let t = use_t("report-triage");
    desk::bulk_bar(
        [("resolve", "resolve", "Resolve"), ("dismiss", "dismiss", "Dismiss")]
            .into_iter()
            .map(|(action, key, english)| {
                view! {
                    <button type="button" class="dk-btn" data-rq-decide=action data-ids="targets" disabled="">
                        {t.s(key, english)}
                    </button>
                }
                .into_any()
            })
            .collect(),
    )
}

/// One report of the ungrouped queue.
fn report(view: &View<'_>, macros: &[Macro], r: Report) -> AnyView {
    let t = use_t("admin");
    let to = ["/api/admin/reports/", &segment(&r.id)].concat();
    let reason = r.reason.replacen('_', " ", 1);
    let open = view.open();
    let act = |label: &'static str, body: serde_json::Value, danger: bool| {
        let act = Act::post(label, to.clone()).body(body);
        if danger { act.danger().view() } else { act.view() }
    };
    let acts = open.then(|| {
        let review = (view.status == "PENDING")
            .then(|| act(t.s("mark-reviewing", "Mark reviewing"), json!({ "action": "review" }), false));
        let remove = REMOVABLE.contains(&r.entity_type.as_str()).then(|| {
            act(
                t.s("resolve-and-remove-content", "Resolve & remove content"),
                json!({ "action": "resolve", "deleteContent": true }),
                true,
            )
        });
        view! {
            {review}
            {act(t.s("resolve", "Resolve"), json!({ "action": "resolve" }), false)}
            {remove}
            {act(t.s("dismiss", "Dismiss"), json!({ "action": "dismiss" }), false)}
        }
    });
    let field = r.target_user.as_ref().filter(|_| open).map(|user| message(macros, user, &reason, r.id.clone()));
    let sanctions = r.target_user.as_ref().filter(|_| open).map(sanctions);
    view! {
        <li>
            <div class="dk-rows__what" data-fields="">
                <p class="dk-line">
                    {desk::badge(reason.clone(), Tone::Bad)}
                    {desk::badge(r.entity_type.clone(), Tone::Plain)}
                    {r.withdrawn
                        .then(|| desk::badge(t.s("report-withdrawn", "Withdrawn by the reporter"), Tone::Warn))}
                    <span class="dk-note">{desk::when(&r.created_at)}</span>
                    {view_link(
                        link(&r.entity_type, &r.entity_id, r.target_user.as_ref()),
                        t.s("view-content", "View content"),
                    )}
                </p>
                {r.details.clone().map(|d| view! { <p dir="auto">{d}</p> })}
                {r.dm.as_ref().map(dm)}
                <p class="dk-line dk-note">
                    <span>{t.s("reported-by", "reported by")} " "</span>
                    {desk::who(&r.reporter)}
                    {r.target_user.as_ref().map(|user| {
                        view! {
                            <span>{t.s("against", "against")} " "</span>
                            {desk::who(user)}
                            {notes(user, r.target_note_count)}
                        }
                    })}
                </p>
                {field}
                <div class="dk-rows__do">{acts} {sanctions}</div>
            </div>
        </li>
    }
    .into_any()
}

/// One reported thing with all its reports.
fn group(address: &Address, view: &View<'_>, macros: &[Macro], g: &Group, answers: &Answers, imp_at: usize) -> AnyView {
    let t = use_t("report-triage");
    let key = format!("{}:{}", g.entity_type, g.entity_id);
    let preview = g.preview.clone().filter(|p| !p.is_empty());
    let label = preview.clone().unwrap_or_else(|| format!("{} {}", g.entity_type, g.entity_id));
    let open = view.open();
    let kind = if g.entity_type == "impersonation" {
        use_t("my-reports").s("kind-impersonation", "Impersonation").to_owned()
    } else {
        g.entity_type.clone()
    };
    let count = t.count("report-count", "{{count}} report", "{{count}} reports", g.count).into_owned();
    let reasons = g
        .reasons
        .iter()
        .map(|r| desk::badge(format!("{} {}", reason_said(&r.reason), r.count), Tone::Bad))
        .collect_view();
    let pick = open.then(|| {
        let said = t.with("select-group", "Select {{target}}", &[("target", &label)]).into_owned();
        view! {
            <label class="dk-pick">
                <input type="checkbox" data-pick="" value=key.clone() aria-label=said />
            </label>
        }
    });
    let reliability = (g.reliability.known > 0).then(|| {
        let said = t
            .with(
                "group-reliability",
                "{{reliable}} of {{known}} reporters usually report things that are upheld",
                &[("reliable", &g.reliability.reliable), ("known", &g.reliability.known)],
            )
            .into_owned();
        view! { <span>{said}</span> }
    });
    let mine = impersonation(address).is_some_and(|(account, _)| account == g.entity_id);
    let two = (g.entity_type == "impersonation").then(|| {
        if mine {
            comparisons(answers, imp_at, impersonation(address).map_or(0, |(_, r)| r.len()))
        } else {
            let ids: Vec<&str> = g.reports.iter().take(4).map(|r| r.id.as_str()).collect();
            let base = view.address(|_| {});
            let sep = if base.contains('?') { "&" } else { "?" };
            let asked = href("", &[("imp", Some(&g.entity_id)), ("of", Some(&ids.join(",")))]);
            let to = [base.as_str(), sep, asked.trim_start_matches('?')].concat();
            let said = use_t("profile-reports").s("comparison-label", "The two accounts side by side");
            view! { <a class="dk-btn" href=to>{said}</a> }.into_any()
        }
    });
    let reports = g
        .reports
        .iter()
        .map(|r| {
            let record = r.reporter_record.as_ref().map(|record| {
                t.with(
                    "reporter-record",
                    "Reports by this member were upheld {{upheld}} of {{decided}} times",
                    &[("upheld", &record.upheld), ("decided", &record.decided)],
                )
                .into_owned()
            });
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="dk-line">
                            {desk::badge(reason_said(&r.reason), Tone::Bad)}
                            {r.withdrawn
                                .then(|| desk::badge(t.s("withdrawn", "Withdrawn by the reporter"), Tone::Warn))}
                            <span class="dk-note">{desk::when(&r.created_at)}</span>
                        </p>
                        {r.details.clone().map(|d| view! { <p dir="auto">{d}</p> })}
                        <p class="dk-line dk-note">
                            <span>{t.s("reported-by", "Reported by")} " " <b>{r.reporter.said()}</b></span>
                            {record.map(|said| view! { <span>{said}</span> })}
                        </p>
                    </div>
                </li>
            }
        })
        .collect_view();
    let capped = (g.count > g.reports.len()).then(|| {
        let said = t
            .with(
                "reports-capped",
                "Showing the newest {{shown}}. A decision covers all of them.",
                &[("shown", &g.reports.len())],
            )
            .into_owned();
        view! { <p class="dk-note">{said}</p> }
    });
    let decide = open.then(|| {
        let field = g.target_user.as_ref().map(|user| {
            let first = g.reasons.first().map(|r| reason_said(&r.reason)).unwrap_or_default();
            message(macros, user, &first, key.clone())
        });
        let button = |action: &'static str, label: &'static str, remove: bool| {
            let class = if remove { "dk-btn dk-btn--danger" } else { "dk-btn" };
            view! {
                <button
                    type="button"
                    class=class
                    data-rq-decide=action
                    data-target=key.clone()
                    data-remove=remove.then_some("")
                >
                    {label}
                </button>
            }
        };
        let remove = REMOVABLE.contains(&g.entity_type.as_str()).then(|| {
            let label = if g.entity_type == "build-comment" {
                t.s("delete-comment", "Delete comment")
            } else {
                t.s("resolve-and-remove", "Resolve and remove content")
            };
            button("resolve", label, true)
        });
        view! {
            {field}
            <div class="dk-rows__do">
                {button("resolve", t.s("resolve", "Resolve"), false)}
                {remove}
                {button("dismiss", t.s("dismiss", "Dismiss"), false)}
            </div>
        }
    });
    view! {
        <li data-group=key.clone() data-count=g.count.to_string()>
            {pick}
            <div class="dk-rows__what">
                <p class="dk-line">
                    <b>{count}</b>
                    {desk::badge(kind, Tone::Plain)}
                    {reasons}
                </p>
                {match g.dm.as_ref() {
                    Some(view) => Some(dm(view)),
                    None => preview.map(|p| view! { <p dir="auto">{p}</p> }.into_any()),
                }}
                <p class="dk-line dk-note">
                    <span>
                        {placed(
                            t.s("group-times", "First report {{first}}, latest {{last}}"),
                            vec![("first", desk::when(&g.first_at)), ("last", desk::when(&g.last_at))],
                        )}
                    </span>
                </p>
                <p class="dk-line dk-note">
                    {g.target_user.as_ref().map(|user| {
                        view! {
                            <span>{t.s("against", "against")} " "</span>
                            {desk::who(user)}
                            {notes(user, g.target_note_count)}
                        }
                    })}
                    {reliability}
                    {view_link(
                        link(&g.entity_type, &g.entity_id, g.target_user.as_ref()),
                        t.s("view-content", "View content"),
                    )}
                </p>
                <details open=mine data-hold=["open:", &key].concat()>
                    <summary class="dk-btn dk-btn--quiet">
                        <span class="rq-shut">{t.s("show-reports", "Show reports")}</span>
                        <span class="rq-open">{t.s("hide-reports", "Hide reports")}</span>
                    </summary>
                    <div class="rq-panel">
                        {two}
                        <ul class="dk-rows">{reports}</ul>
                        {capped}
                        {decide}
                    </div>
                </details>
            </div>
        </li>
    }
    .into_any()
}

#[derive(Deserialize)]
struct Claims {
    hosts: Vec<Claimed>,
}

#[derive(Deserialize)]
struct Claimed {
    host: String,
    verified: bool,
    others: Vec<Claimer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Claimer {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
    verified: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comparison {
    accused: Option<Side>,
    impersonated: Option<Side>,
    name_similarity: f64,
    contested_hosts: Vec<Contested>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Side {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
    created_at: String,
    previous_handles: Vec<Former>,
    claimed_hosts: Vec<Host>,
}

#[derive(Deserialize)]
struct Former {
    handle: String,
}

#[derive(Deserialize)]
struct Host {
    host: String,
    verified: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contested {
    host: String,
    accused_verified: bool,
    impersonated_verified: bool,
}

fn side(heading: &'static str, of: Option<&Side>) -> AnyView {
    let t = use_t("profile-reports");
    let body = match of {
        None => view! { <p class="dk-note">{t.s("comparison-gone", "This account no longer exists.")}</p> }.into_any(),
        Some(s) => {
            let who = desk::who(&Who {
                id: Some(s.user_id.clone()),
                name: s.name.clone(),
                image: s.image.clone(),
                handle: s.handle.clone(),
                ..Who::default()
            });
            let former = (!s.previous_handles.is_empty()).then(|| {
                let said: Vec<String> = s.previous_handles.iter().map(|f| format!("@{}", f.handle)).collect();
                view! {
                    <p class="dk-note">{t.s("comparison-former-handles", "Former handles")} " " {said.join(", ")}</p>
                }
            });
            let sites = if s.claimed_hosts.is_empty() {
                view! { <p class="dk-note">{t.s("comparison-no-websites", "None")}</p> }.into_any()
            } else {
                let of = s
                    .claimed_hosts
                    .iter()
                    .map(|h| {
                        let proved = h.verified.then(|| [" · ", t.s("verified", "verified")].concat());
                        view! { <li class="dk-note"><bdi>{h.host.clone()}</bdi>{proved}</li> }
                    })
                    .collect_view();
                view! { <ul>{of}</ul> }.into_any()
            };
            view! {
                {who}
                <p class="dk-note">{desk::when(&s.created_at)}</p>
                {former}
                <p class="dk-note">{t.s("comparison-websites", "Websites on the profile")}</p>
                {sites}
            }
            .into_any()
        }
    };
    view! { <div><h3>{heading}</h3>{body}</div> }.into_any()
}

/// `answers[at]` are the claimed websites, and the `n` after it each a comparison.
fn comparisons(answers: &Answers, at: usize, n: usize) -> AnyView {
    let t = use_t("profile-reports");
    let verified = t.s("verified", "verified");
    let unproved = t.s("not-verified", "not verified");
    let each = (1..=n)
        .map(|i| match answers.found::<Comparison>(at + i) {
            None => view! { <p role="alert">{t.s("comparison-error", "The two accounts could not be loaded.")}</p> }
                .into_any(),
            Some(c) => {
                let alike = t
                    .with(
                        "comparison-similarity",
                        "The display names are {{percent}}% alike.",
                        &[("percent", &desk::decimal((c.name_similarity * 100.0).round()))],
                    )
                    .into_owned();
                let contested = (!c.contested_hosts.is_empty()).then(|| {
                    let of = c
                        .contested_hosts
                        .iter()
                        .map(|h| {
                            let state = t
                                .with(
                                    "comparison-contested-state",
                                    "Reported account: {{reported}}. Other account: {{copied}}.",
                                    &[
                                        ("reported", &if h.accused_verified { verified } else { unproved }),
                                        ("copied", &if h.impersonated_verified { verified } else { unproved }),
                                    ],
                                )
                                .into_owned();
                            view! { <li><bdi>{h.host.clone()}</bdi> " " <span class="dk-note">{state}</span></li> }
                        })
                        .collect_view();
                    view! { <h3>{t.s("comparison-contested", "Websites both accounts claim")}</h3> <ul>{of}</ul> }
                });
                view! {
                    <div class="rq-pair">
                        {side(t.s("comparison-accused", "Reported account"), c.accused.as_ref())}
                        {side(t.s("comparison-impersonated", "Said to be copied"), c.impersonated.as_ref())}
                    </div>
                    <p class="dk-note">{alike}</p>
                    {contested}
                }
                .into_any()
            }
        })
        .collect_view();
    let claims = match answers.found::<Claims>(at) {
        None => view! { <p role="alert">{t.s("claims-error", "The websites could not be loaded.")}</p> }.into_any(),
        Some(c) if c.hosts.is_empty() => {
            view! { <p class="dk-note">{t.s("claims-none", "The reported account claims no website.")}</p> }.into_any()
        }
        Some(c) => {
            let of = c
                .hosts
                .iter()
                .map(|h| {
                    let own = if h.verified {
                        t.s("claims-reported-verified", "verified by the reported account")
                    } else {
                        t.s("claims-reported-unverified", "not verified by the reported account")
                    };
                    let others = if h.others.is_empty() {
                        view! { <p class="dk-note">{t.s("claims-no-others", "No other account claims it.")}</p> }
                            .into_any()
                    } else {
                        let of = h
                            .others
                            .iter()
                            .map(|o| {
                                let who = match o.handle.as_ref() {
                                    Some(handle) => {
                                        let to = localized(&["/u/", &segment(handle)].concat());
                                        let said = format!("@{handle}");
                                        view! { <a href=to target="_blank" rel="noreferrer">{said}</a> }.into_any()
                                    }
                                    None => {
                                        let said = o.name.clone().unwrap_or_else(|| o.user_id.clone());
                                        view! { <bdi>{said}</bdi> }.into_any()
                                    }
                                };
                                let proved = o.verified.then(|| [" · ", verified].concat());
                                view! { <li class="dk-note">{who}{proved}</li> }
                            })
                            .collect_view();
                        view! { <ul>{of}</ul> }.into_any()
                    };
                    view! { <li><bdi>{h.host.clone()}</bdi> " " <span class="dk-note">{own}</span>{others}</li> }
                })
                .collect_view();
            view! { <ul>{of}</ul> }.into_any()
        }
    };
    view! {
        <div class="rq-panel">
            {each}
            <h3>{t.s("claims-heading", "Other accounts claiming the same websites")}</h3>
            {claims}
        </div>
    }
    .into_any()
}
