//! /admin/feedback (`FeedbackInbox.tsx`, `FeedbackDetailDialog.tsx`): what members sent, by status, category and
//! words. `?id=` opens one over the list, with its context and the form that answers it.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;

const API: &str = "/api/admin/feedback";
const STATUSES: [(&str, &str, &str); 3] = [
    ("new", "status-new", "New"),
    ("in_progress", "status-in-progress", "In progress"),
    ("closed", "status-closed", "Closed"),
];
const CATEGORIES: [(&str, &str, &str); 5] = [
    ("bug", "category-bug", "Bug"),
    ("accessibility", "category-accessibility", "Accessibility"),
    ("feature", "category-feature", "Idea"),
    ("general", "category-general", "General"),
    ("other", "category-other", "Other"),
];
const OUTCOMES: [(&str, &str, &str); 5] = [
    ("fixed", "outcome-fixed", "Fixed"),
    ("wont_fix", "outcome-wont-fix", "Will not fix"),
    ("duplicate", "outcome-duplicate", "Duplicate"),
    ("not_reproducible", "outcome-not-reproducible", "Could not reproduce"),
    ("answered", "outcome-answered", "Answered"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Inbox {
    rows: Vec<Row>,
    next_cursor: Option<String>,
    counts: Option<Counts>,
}

#[derive(Deserialize)]
struct Counts {
    new: u64,
    in_progress: u64,
    closed: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    category: String,
    first_line: String,
    status: String,
    outcome: Option<String>,
    created_at: String,
    user: Member,
}

#[derive(Deserialize)]
struct Member {
    id: String,
    name: String,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct One {
    feedback: Detail,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    id: String,
    category: String,
    message: String,
    assistive_tech: Option<String>,
    context: Option<Context>,
    status: String,
    outcome: Option<String>,
    admin_note: Option<String>,
    reply: Option<String>,
    reply_notified_at: Option<String>,
    created_at: String,
    user: Member,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Context {
    r#where: Option<String>,
    path: Option<String>,
    viewport: Option<String>,
    edition: Option<String>,
    locale: Option<String>,
    build: Option<String>,
    errors: Option<Vec<String>>,
}

fn word(of: &[(&str, &'static str, &'static str)], value: &str) -> String {
    let t = use_t("feedback-inbox");
    of.iter().find(|w| w.0 == value).map_or_else(|| value.to_owned(), |w| t.s(w.1, w.2).to_owned())
}

struct Asked<'a> {
    status: &'static str,
    category: Option<&'a str>,
    q: Option<&'a str>,
}

fn asked(address: &Address) -> Asked<'_> {
    let status = address.query("status");
    Asked {
        status: STATUSES.iter().find(|s| status == Some(s.0)).map_or("new", |s| s.0),
        category: address.query("category").filter(|c| CATEGORIES.iter().any(|k| k.0 == *c)),
        q: address.query("q").map(str::trim).filter(|q| !q.is_empty()),
    }
}

/// The list's address: `page` of this page or its API, with what is asked, and `more` of it.
fn listed(address: &Address, page: &str, more: (&str, Option<&str>)) -> String {
    let Asked { status, category, q } = asked(address);
    href(page, &[("status", Some(status)), ("category", category), ("q", q), more])
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let mut asks = vec![listed(address, API, ("after", address.query("after")))];
    if let Some(id) = address.query("id").filter(|id| !id.is_empty()) {
        asks.push([API, "/", &segment(id)].concat());
    }
    desk::asks(asks)
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feedback-inbox");
    let Asked { status, category, q } = asked(address);
    let inbox = answers.found::<Inbox>(1);
    let counts = inbox.as_ref().and_then(|i| i.counts.as_ref());
    let tabs = desk::tabs(
        t.s("tabs-label", "Feedback status"),
        "/admin/feedback",
        "status",
        status,
        STATUSES
            .iter()
            .map(|(value, key, english)| {
                let count = counts.map(|c| match *value {
                    "new" => c.new,
                    "in_progress" => c.in_progress,
                    _ => c.closed,
                });
                (*value, t.s(key, english).to_owned(), count)
            })
            .collect(),
    );
    let mut options = vec![(String::new(), t.s("filter-any", "Any category").to_owned())];
    options.extend(CATEGORIES.iter().map(|(value, key, english)| (value.to_string(), t.s(key, english).to_owned())));
    let filters = desk::filters(
        "/admin/feedback",
        vec![("status", status.to_owned())],
        view! {
            {desk::field(
                t.s("search-label", "Search messages"),
                view! {
                    <input
                        type="search"
                        name="q"
                        maxlength="100"
                        value=q.unwrap_or_default().to_owned()
                        placeholder=t.s("search-placeholder", "Words in the message")
                    />
                },
            )}
            {desk::field(
                t.s("filter-category", "Category"),
                desk::select("category", category.unwrap_or_default(), options),
            )}
        },
    );
    let one = address.query("id").filter(|id| !id.is_empty()).map(|_| match answers.found::<One>(2) {
        None => view! { <p class="dk-empty" role="alert">{t.s("detail-error", "Could not load this feedback.")}</p> }
            .into_any(),
        Some(one) => detail(address, one.feedback),
    });
    let window =
        q.map(|_| view! { <p class="dk-note">{t.s("search-window", "Searching the newest 5,000 messages.")}</p> });
    let list = match inbox {
        None => desk::empty(t.s("list-error", "Could not load feedback.")),
        Some(inbox) if inbox.rows.is_empty() => {
            desk::empty(t.s("list-empty-description", "No feedback matches these filters."))
        }
        Some(inbox) => {
            let rows = inbox
                .rows
                .into_iter()
                .map(|r| {
                    let open = localized(&listed(address, "/admin/feedback", ("id", Some(&r.id))));
                    let outcome = (r.status == "closed")
                        .then(|| r.outcome.as_deref().map(|o| desk::badge(word(&OUTCOMES, o), Tone::Plain)))
                        .flatten();
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <a href=open dir="auto"><b>{r.first_line}</b></a>
                                <p class="dk-line dk-note">
                                    <span>{r.user.name}</span>
                                    <span>{word(&CATEGORIES, &r.category)}</span>
                                    {outcome}
                                    <span>{desk::when(&r.created_at)}</span>
                                </p>
                            </div>
                        </li>
                    }
                })
                .collect_view();
            let more = inbox.next_cursor.map(|cursor| {
                let to = localized(&listed(address, "/admin/feedback", ("after", Some(&cursor))));
                view! { <a class="dk-btn" href=to>{t.s("load-more", "Load more")}</a> }
            });
            view! { <ul class="dk-rows">{rows}</ul> {more} }.into_any()
        }
    };
    let frame = Frame::of("/admin/feedback").title(t.s("page-title", "Feedback"));
    desk::page(address, answers, frame, view! { {tabs} {filters} {one} {window} {list} })
}

fn detail(address: &Address, row: Detail) -> AnyView {
    let t = use_t("feedback-inbox");
    let close = localized(&listed(address, "/admin/feedback", ("after", address.query("after"))));
    let context = row.context.unwrap_or_default();
    let tech = row.assistive_tech.map(|tech| match tech.as_str() {
        "screen_reader" => t.s("tech-screen-reader", "Screen reader").to_owned(),
        "magnifier" => t.s("tech-magnifier", "Magnifier").to_owned(),
        "voice_control" => t.s("tech-voice-control", "Voice control").to_owned(),
        "keyboard" => t.s("tech-keyboard", "Keyboard only").to_owned(),
        "switch" => t.s("tech-switch", "Switch device").to_owned(),
        "other" => t.s("tech-other", "Something else").to_owned(),
        _ => tech,
    });
    let facts: Vec<(&'static str, String)> = [
        (t.s("field-tech", "What were you using?"), tech),
        (t.s("field-where", "Where"), context.r#where),
        (t.s("context-path", "Page"), context.path),
        (t.s("context-viewport", "Screen size"), context.viewport),
        (t.s("context-edition", "Day or Night"), context.edition),
        (t.s("context-locale", "Language"), context.locale),
        (t.s("context-build", "Site version"), context.build),
        (t.s("context-errors", "Recent errors"), context.errors.filter(|e| !e.is_empty()).map(|e| e.join(" / "))),
    ]
    .into_iter()
    .filter_map(|(label, value)| value.filter(|v| !v.is_empty()).map(|v| (label, v)))
    .collect();
    let facts = if facts.is_empty() {
        view! { <p class="dk-note">{t.s("detail-no-context", "The member sent no context.")}</p> }.into_any()
    } else {
        let facts = facts
            .into_iter()
            .map(|(label, value)| view! { <dt class="dk-note">{label}</dt> <dd dir="auto">{value}</dd> })
            .collect_view();
        view! { <dl class="rq-facts">{facts}</dl> }.into_any()
    };
    let member = localized(&href(
        "/admin/users",
        &[("q", Some(row.user.handle.as_deref().unwrap_or(&row.user.name))), ("open", Some(&row.user.id))],
    ));
    let status_options = STATUSES
        .iter()
        .map(|(value, key, english)| {
            let on = *value == row.status;
            view! { <option value=*value selected=on>{t.s(key, english)}</option> }
        })
        .collect_view();
    let outcome = row.outcome.clone().unwrap_or_default();
    let mut outcomes = vec![(String::new(), t.s("detail-outcome-choose", "Choose an outcome").to_owned())];
    outcomes.extend(OUTCOMES.iter().map(|(value, key, english)| (value.to_string(), t.s(key, english).to_owned())));
    let outcome_options = outcomes
        .into_iter()
        .map(|(value, said)| {
            let on = value == outcome;
            view! { <option value=value selected=on>{said}</option> }
        })
        .collect_view();
    let note = row.admin_note.unwrap_or_default();
    let reply = row.reply.unwrap_or_default();
    let told = match row.reply_notified_at.as_deref() {
        Some(at) => view! {
            <p class="dk-note">
                {t.s("desk-told", "The member was told on")} " " {desk::when(at)} ". "
                {t.s("desk-tells-again", "Changing the reply tells them again.")}
            </p>
        }
        .into_any(),
        None => view! {
            <p class="dk-note">
                {t.s("detail-reply-hint", "The member gets one notification and sees this under Your feedback.")}
            </p>
        }
        .into_any(),
    };
    let to = [API, "/", &segment(&row.id)].concat();
    view! {
        <section class="dk-sheet rq-panel" aria-label=t.s("detail-title", "Feedback")>
            <p class="dk-line dk-note">
                <span>{word(&CATEGORIES, &row.category)}</span>
                <span>{desk::when(&row.created_at)}</span>
                <a class="dk-btn dk-btn--quiet rq-end" href=close>{use_t("admin").s("desk-close", "Close")}</a>
            </p>
            <p class="dk-quote" dir="auto">{row.message}</p>
            <h3>{t.s("detail-member", "Member")}</h3>
            <p><a href=member>{row.user.name.clone()}</a></p>
            <h3>{t.s("detail-context", "Context")}</h3>
            {facts}
            <form class="dk-form" data-send="PATCH" data-to=to data-changed="" data-said=t.s("toast-saved", "Saved.") data-said-notified=t.s("toast-replied", "Saved. The member has been told.")>
                <div class="dk-form__row">
                    <label class="dk-field">
                        <span>{t.s("detail-status", "Status")}</span>
                        <select name="status" data-pair="" data-was=row.status.clone()>
                            {status_options}
                        </select>
                    </label>
                    <label class="dk-field rq-outcome">
                        <span>{t.s("detail-outcome", "Close with outcome")}</span>
                        <select name="outcome" data-pair="" data-was=row.outcome.clone().unwrap_or_default()>
                            {outcome_options}
                        </select>
                    </label>
                </div>
                <label class="dk-field">
                    <span>{t.s("detail-note", "Internal note")}</span>
                    <textarea name="adminNote" rows="3" maxlength="1000" data-empty="" data-was=note.clone()>
                        {note.clone()}
                    </textarea>
                    <small class="dk-note">{t.s("detail-note-hint", "Only admins see this.")}</small>
                </label>
                <label class="dk-field">
                    <span>{t.s("detail-reply", "Reply to the member")}</span>
                    <textarea name="reply" rows="3" maxlength="1000" data-was=reply.clone()>{reply.clone()}</textarea>
                    {told}
                </label>
                <p class="dk-note rq-needs">{t.s("detail-outcome-required", "Choose an outcome to close this.")}</p>
                <button type="submit" class="dk-btn">{t.s("detail-save", "Save")}</button>
            </form>
        </section>
    }
    .into_any()
}
