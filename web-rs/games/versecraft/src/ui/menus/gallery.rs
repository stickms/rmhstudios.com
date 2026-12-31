//! The seed gallery (`SeedGallery.tsx`): browse, rate, continue, take down, report and publish. What a member may do is
//! asked both where a control is drawn and where its message is taken; the server has the last word.

use kit::{Cx, Html, T, html, use_t};
use serde::{Deserialize, Serialize};

use super::parts::{BUTTON, FLAG, GHOST, INPUT, SHARE, TRASH, dialog, icon};
use super::{Local, Msg, field, press, say};
use crate::engine::json::number;
use crate::engine::seed_gallery::{FORK, Listing, Listings, RATE, SEEDS, title_fits};
use crate::engine::store::{Act, Store};

const REPORT: &str = "/api/moderation/report";
const DETAILS_MAX: usize = 1000;
const STAR: &str = "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z";

/// `REPORT_REASONS`, with their key and English.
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

#[derive(Default)]
pub struct Gallery {
    pub open: bool,
    newest: bool,
    rows: Option<Vec<Listing>>,
    failed: bool,
    /// The row being taken down, while it is asked about.
    pub asking: Option<String>,
    pub report: Option<Report>,
    pub publish: Option<Publish>,
}

#[derive(Default)]
pub struct Report {
    id: String,
    reason: Option<usize>,
    details: String,
    sending: bool,
}

#[derive(Default)]
pub struct Publish {
    seed: String,
    title: String,
    busy: bool,
}

/// What the gallery hears and is pressed.
#[derive(Serialize, Deserialize)]
pub enum Ask {
    Sort(bool),
    Rows { sort: bool, text: Option<String> },
    Rate(String, u8),
    Rated { id: String, stars: u8, text: Option<String> },
    Fork(String),
    TakeDown(String),
    Keep,
    Remove,
    Removed { id: String, status: u16, text: String },
    Report(String),
    Reason(usize),
    Details(String),
    SendReport,
    Reported { status: u16, text: String },
    CloseReport,
    OpenPublish(String),
    Title(String),
    Publish,
    Published { status: u16, text: String },
    ClosePublish,
    Close,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answered {
    average: f64,
    rating_count: f64,
    already_reported: bool,
    error: Option<String>,
}

fn read(text: &str) -> Answered {
    kit::json::read(text).unwrap_or_default()
}

fn ok(status: u16) -> bool {
    (200..300).contains(&status)
}

pub fn open<M: 'static>(local: &mut Local, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
    local.gallery.open = true;
    load(local.gallery.newest, cx, wrap);
}

fn load<M: 'static>(newest: bool, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
    let path = [SEEDS, "?sort=", if newest { "new" } else { "top" }].concat();
    cx.get(&path, move |answer| {
        let text = answer.ok().then_some(answer.text);
        wrap(Msg::Seeds(Ask::Rows { sort: newest, text }))
    });
}

pub fn update<M: 'static>(local: &mut Local, ask: Ask, store: &Store, cx: &mut Cx<M>, wrap: fn(Msg) -> M) -> Vec<Act> {
    let member = store.state.is_logged_in;
    let words = use_t("f-async-games");
    let reports = use_t("workshop-reports");
    let g = &mut local.gallery;
    match ask {
        Ask::Sort(newest) => {
            if g.newest != newest {
                g.newest = newest;
                g.failed = false;
                load(newest, cx, wrap);
            }
        }
        Ask::Rows { sort, text } => {
            if sort != g.newest {
                return Vec::new();
            }
            match text.and_then(|text| kit::json::read::<Listings>(&text)) {
                Some(found) => (g.rows, g.failed) = (Some(found.listings), false),
                None => g.failed = true,
            }
        }
        Ask::Rate(id, stars) => {
            let others = g.rows.iter().flatten().any(|r| r.id == id && !r.mine);
            if !member || !others || !(1..=5).contains(&stars) {
                return Vec::new();
            }
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                listing_id: &'a str,
                stars: u8,
            }
            let body = Body { listing_id: &id, stars };
            let row = id.clone();
            cx.send("POST", RATE, Some(&body), move |answer| {
                let text = answer.ok().then_some(answer.text);
                wrap(Msg::Seeds(Ask::Rated { id: row, stars, text }))
            });
        }
        Ask::Rated { id, stars, text } => match text {
            Some(text) => {
                let said = read(&text);
                if let Some(row) = g.rows.iter_mut().flatten().find(|r| r.id == id) {
                    row.my_stars = f64::from(stars);
                    row.average = said.average;
                    row.rating_count = said.rating_count;
                }
            }
            None => say(local, words.s("gallery-rate-error", "Could not save your rating."), true, cx, wrap),
        },
        Ask::Fork(id) => {
            let Some(row) = g.rows.iter().flatten().find(|r| r.id == id) else { return Vec::new() };
            let seed = row.seed.clone();
            // Counted and not waited for.
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                listing_id: &'a str,
            }
            cx.tell("POST", FORK, Some(&Body { listing_id: &id }));
            g.open = false;
            return vec![Act::Start { seed: Some(seed), prompt: None, name: None }];
        }
        Ask::TakeDown(id) => {
            if member && g.rows.iter().flatten().any(|r| r.id == id && r.mine) {
                g.asking = Some(id);
            }
        }
        Ask::Keep => g.asking = None,
        Ask::Remove => {
            let Some(id) = g.asking.take() else { return Vec::new() };
            if !member || !g.rows.iter().flatten().any(|r| r.id == id && r.mine) {
                return Vec::new();
            }
            // An id of the server's is letters and digits: it goes into the address as it is, or not at all.
            if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                return Vec::new();
            }
            let path = [SEEDS, "/", &id].concat();
            cx.send("DELETE", &path, None::<&()>, move |answer| {
                wrap(Msg::Seeds(Ask::Removed { id, status: answer.status, text: answer.text }))
            });
        }
        Ask::Removed { id, status, text } => {
            if ok(status) {
                if let Some(rows) = &mut g.rows {
                    rows.retain(|r| r.id != id);
                }
                say(local, reports.s("takedown-done", "Taken down. You can publish another."), false, cx, wrap);
            } else {
                let fallback = reports.s("takedown-error", "Could not take this story down.");
                say(local, &read(&text).error.unwrap_or_else(|| fallback.to_owned()), true, cx, wrap);
            }
        }
        Ask::Report(id) => {
            if member && g.rows.iter().flatten().any(|r| r.id == id && !r.mine) {
                g.report = Some(Report { id, ..Report::default() });
            }
        }
        Ask::Reason(i) => {
            if let Some(report) = &mut g.report {
                report.reason = (i < REASONS.len()).then_some(i);
            }
        }
        Ask::Details(text) => {
            if let Some(report) = &mut g.report {
                report.details = text.chars().take(DETAILS_MAX).collect();
            }
        }
        Ask::SendReport => {
            let Some(report) = g.report.as_mut().filter(|r| member && !r.sending) else { return Vec::new() };
            let Some(reason) = report.reason.and_then(|i| REASONS.get(i)) else { return Vec::new() };
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                entity_type: &'a str,
                entity_id: &'a str,
                reason: &'a str,
                #[serde(skip_serializing_if = "str::is_empty")]
                details: &'a str,
            }
            let body = Body {
                entity_type: "versecraft-seed",
                entity_id: &report.id,
                reason: reason.0,
                details: report.details.trim(),
            };
            cx.send("POST", REPORT, Some(&body), move |answer| {
                wrap(Msg::Seeds(Ask::Reported { status: answer.status, text: answer.text }))
            });
            report.sending = true;
        }
        Ask::Reported { status, text } => {
            let moderation = use_t("c-moderation");
            if ok(status) {
                g.report = None;
                if read(&text).already_reported {
                    let words = use_t("my-reports").s("already-reported", "You already have an open report on this.");
                    say(local, words, false, cx, wrap);
                } else {
                    say(local, moderation.s("toast-success", "Thanks — our team will review this."), false, cx, wrap);
                }
            } else {
                if let Some(report) = &mut g.report {
                    report.sending = false;
                }
                let words = if status == 401 {
                    moderation.s("toast-sign-in", "Please sign in to report content.")
                } else {
                    moderation.s("toast-error", "Could not submit report. Please try again.")
                };
                say(local, words, true, cx, wrap);
            }
        }
        Ask::CloseReport => g.report = None,
        Ask::OpenPublish(seed) => {
            if member {
                // The title typed before is still there, as React keeps it.
                let title = g.publish.take().map(|p| p.title).unwrap_or_default();
                g.publish = Some(Publish { seed, title, busy: false });
            }
        }
        Ask::Title(title) => {
            if let Some(publish) = &mut g.publish {
                publish.title = title.chars().take(80).collect();
            }
        }
        Ask::Publish => {
            let Some(publish) = g.publish.as_mut().filter(|p| member && !p.busy && title_fits(&p.title)) else {
                return Vec::new();
            };
            #[derive(Serialize)]
            struct Body<'a> {
                seed: &'a str,
                title: &'a str,
            }
            let body = Body { seed: &publish.seed, title: publish.title.trim() };
            cx.send("POST", SEEDS, Some(&body), move |answer| {
                wrap(Msg::Seeds(Ask::Published { status: answer.status, text: answer.text }))
            });
            publish.busy = true;
        }
        Ask::Published { status, text } => {
            if let Some(publish) = &mut g.publish {
                publish.busy = false;
            }
            let (message, bad) = match status {
                200..300 => {
                    g.publish = None;
                    (words.s("publish-done", "Published to the seed gallery."), false)
                }
                409 if read(&text).error.as_deref() == Some("limit") => {
                    (words.s("publish-limit", "You have published the maximum number of seeds."), true)
                }
                409 => (words.s("publish-dupe", "This seed is already in the gallery."), true),
                404 => (
                    words.s("publish-unsaved", "This world is not saved yet. Play a little further, then try again."),
                    true,
                ),
                _ => (words.s("publish-error", "Could not publish this seed."), true),
            };
            say(local, message, bad, cx, wrap);
        }
        Ask::ClosePublish => g.publish = None,
        Ask::Close => g.open = false,
    }
    Vec::new()
}

fn gallery_press(ask: Ask) -> String {
    press(Msg::Seeds(ask))
}

/// "Publish this seed", for members.
pub fn publish_button(store: &Store, seed: &str) -> Html {
    if !store.state.is_logged_in {
        return html! {};
    }
    html! {
        button type="button" data-do=(gallery_press(Ask::OpenPublish(seed.to_owned())))
            class="inline-flex items-center gap-1.5 rounded px-2 py-1 pointer-coarse:min-h-11 text-xs transition hover:brightness-125"
            style="background-color:rgba(196,163,90,0.12);border:1px solid rgba(196,163,90,0.3);color:#e8e0d0" {
            (icon(SHARE, "size-3"))
            (use_t("f-async-games").s("publish-open", "Publish to gallery"))
        }
    }
}

fn stars(row: &Listing, can: bool, t: &T) -> Html {
    let shown = if row.my_stars > 0.0 { row.my_stars } else { f64::from(kit::js::round(row.average)) };
    let label = t.s("gallery-rating", "Rating");
    let star = |n: u8| {
        let class = if f64::from(n) <= shown {
            "size-4 fill-site-warning text-site-warning"
        } else {
            "size-4 text-site-text-muted"
        };
        html! {
            svg class=(class) viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
                stroke-linejoin="round" aria-hidden="true" focusable="false" { path d=(STAR) {} }
        }
    };
    html! {
        @if can {
            span class="inline-flex items-center" role="radiogroup" aria-label=(label) {
                @for n in 1..=5u8 {
                    button type="button" role="radio" aria-label=(n) class="flex h-11 w-9 items-center justify-center"
                        aria-checked=(if row.my_stars == f64::from(n) || (row.my_stars == 0.0 && shown == f64::from(n)) { "true" } else { "false" })
                        data-do=(gallery_press(Ask::Rate(row.id.clone(), n))) {
                        (star(n))
                    }
                }
            }
        } @else {
            // Said in words, as the stars are only drawn.
            span class="inline-flex items-center" role="img" aria-label={ (label) " " (number(shown)) "/5" } {
                @for n in 1..=5u8 { span { (star(n)) } }
            }
        }
    }
}

fn list(store: &Store, g: &Gallery, t: &T) -> Html {
    let member = store.state.is_logged_in;
    let reports = use_t("workshop-reports");
    let tab = |newest: bool, words: &str| {
        let on = g.newest == newest;
        html! {
            button type="button" role="tab" aria-selected=(if on { "true" } else { "false" }) data-at="gallery-tab"
                data-do=(gallery_press(Ask::Sort(newest)))
                class={ "vc-tab flex flex-1 items-center justify-center min-h-10 px-4 py-2.5 pointer-coarse:min-h-11 text-sm font-medium whitespace-nowrap rounded-site-sm border text-site-text "
                    (if on { "vc-tab--on border-site-border" } else { "border-transparent" }) } {
                (words)
            }
        }
    };
    html! {
        div class="vc-tabs flex gap-1 p-1 rounded-site border border-site-border" role="tablist" aria-label=(t.s("gallery-sort", "Sort seeds")) {
            (tab(false, t.s("gallery-sort-top", "Top rated")))
            (tab(true, t.s("gallery-sort-new", "Newest")))
        }
        @if g.failed {
            p class="text-sm text-site-danger" role="alert" { (t.s("gallery-error", "The gallery did not load.")) }
        } @else if let Some(rows) = &g.rows {
            @if rows.is_empty() {
                p class="text-sm text-site-text-muted" { (t.s("gallery-empty", "Nothing published yet. Finish a chapter and share yours.")) }
            } @else {
                ul class="max-h-[55dvh] space-y-2 overflow-y-auto" {
                    @for row in rows {
                        @let author = row.author.as_deref().unwrap_or_else(|| t.s("gallery-anon", "a reader"));
                        li class="surface-card space-y-2 rounded-site p-4" data-key=(row.id) {
                            div class="flex items-start justify-between gap-2" {
                                div class="min-w-0" {
                                    p dir="auto" class="truncate text-sm font-semibold text-site-text" { (row.title) }
                                    p class="truncate text-xs text-site-text-muted" {
                                        (t.with("gallery-by", "by {{name}}", &[("name", &author)]))
                                        " · "
                                        (t.count("gallery-forks", "{{count}} continuation", "{{count}} continuations", row.forks as i64))
                                    }
                                }
                                button type="button" class=(BUTTON) data-do=(gallery_press(Ask::Fork(row.id.clone()))) {
                                    (t.s("gallery-continue", "Continue this story"))
                                }
                            }
                            div class="flex flex-wrap items-center gap-2 text-xs text-site-text-muted" {
                                (stars(row, member && !row.mine, t))
                                span {
                                    @if row.rating_count != 0.0 { (number(row.average)) " · " (number(row.rating_count)) }
                                    @else { (t.s("gallery-unrated", "No ratings yet")) }
                                }
                                @if member && row.mine {
                                    button type="button" class=(GHOST) data-do=(gallery_press(Ask::TakeDown(row.id.clone()))) {
                                        (icon(TRASH, "size-3"))
                                        (reports.s("takedown-open", "Take down"))
                                    }
                                } @else if member {
                                    button type="button" class=(GHOST) data-do=(gallery_press(Ask::Report(row.id.clone()))) {
                                        (icon(FLAG, "size-3"))
                                        (reports.s("report-story", "Report"))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } @else {
            p class="text-sm text-site-text-muted" role="status" { (t.s("gallery-loading", "Loading…")) }
        }
    }
}

fn report_body(report: &Report) -> Html {
    let t = use_t("c-moderation");
    html! {
        fieldset class="space-y-1.5" {
            @for (i, (value, key, english)) in REASONS.iter().enumerate() {
                @let on = report.reason == Some(i);
                label class={ "flex cursor-pointer items-center gap-3 rounded-site-sm border px-3 py-2 pointer-coarse:min-h-11 text-sm "
                    (if on { "border-site-accent bg-site-bg-subtle text-site-text" } else { "border-site-border text-site-text-muted" }) } {
                    input type="radio" name="report-reason" value=(value) checked[on]
                        data-change=(press(Msg::Seeds(Ask::Reason(i))));
                    (t.s(key, english))
                }
            }
        }
        textarea aria-label=(t.s("field-report-details", "Report details")) maxlength="1000" rows="3"
            data-input=(field(|text| Msg::Seeds(Ask::Details(text)))) class={ (INPUT) " h-auto resize-none py-2" }
            placeholder=(t.s("details-placeholder", "Add any details (optional)")) { (report.details) }
        div class="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end" {
            button type="button" class=(GHOST) disabled[report.sending] data-do=(gallery_press(Ask::CloseReport)) {
                (t.s("cancel", "Cancel"))
            }
            button type="button" class=(BUTTON) disabled[report.reason.is_none() || report.sending]
                data-do=(gallery_press(Ask::SendReport)) {
                @if report.sending { (t.s("submitting", "Submitting…")) } @else { (t.s("submit-report", "Submit report")) }
            }
        }
    }
}

/// The dialogs, the one on top last.
pub fn dialogs(store: &Store, local: &Local) -> Html {
    let g = &local.gallery;
    let t = use_t("f-async-games");
    let reports = use_t("workshop-reports");
    let member = store.state.is_logged_in;
    html! {
        @if g.open {
            (dialog("gallery", t.s("gallery-title", "Seed gallery"),
                t.s("gallery-help", "Stories other players published. Continue one with your own name and cast."),
                Msg::Seeds(Ask::Close), list(store, g, &t)))
        }
        @if g.asking.is_some() {
            (dialog("takedown", reports.s("takedown-title", "Take this story down?"),
                reports.s("takedown-help", "It leaves the gallery with its ratings. Players who already continued it keep their copy."),
                Msg::Seeds(Ask::Keep), html! {
                    div class="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end" {
                        button type="button" class=(BUTTON) data-do=(gallery_press(Ask::Keep)) {
                            (use_t("c-ui").s("cancel", "Cancel"))
                        }
                        button type="button" class={ (BUTTON) " !border-site-danger !text-site-danger" }
                            data-do=(gallery_press(Ask::Remove)) {
                            (reports.s("takedown-confirm", "Take down"))
                        }
                    }
                }))
        }
        @if let Some(report) = &g.report {
            (dialog("report", use_t("c-moderation").s("dialog-title", "Report content"),
                use_t("c-moderation").s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting."),
                Msg::Seeds(Ask::CloseReport), report_body(report)))
        }
        @if let Some(publish) = g.publish.as_ref().filter(|_| member) {
            (dialog("publish", t.s("publish-title", "Publish this story seed"),
                t.s("publish-help", "Give it a title. Anyone can then continue this world with their own cast."),
                Msg::Seeds(Ask::ClosePublish), html! {
                    input class=(INPUT) value=(publish.title) maxlength="80" aria-label=(t.s("publish-field", "Title"))
                        placeholder=(t.s("publish-placeholder", "A title for your story"))
                        data-input=(field(|title| Msg::Seeds(Ask::Title(title))));
                    button type="button" class=(BUTTON) disabled[publish.busy || !title_fits(&publish.title)]
                        aria-busy=[publish.busy.then_some("true")] data-do=(gallery_press(Ask::Publish)) {
                        (t.s("publish-submit", "Publish"))
                    }
                }))
        }
    }
}
