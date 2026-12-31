//! /admin/appeals (`appeals.tsx`, `RemovalReviewsPanel.tsx`): strikes being contested, longest waiting first, and the
//! second looks at what a report took down. `?view=UPHELD|OVERTURNED|REMOVALS`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use super::kinds;
use crate::address::{Address, href, segment};
use crate::i18n::use_t;

#[derive(Deserialize)]
struct Queue {
    items: Vec<Appeal>,
    #[serde(default)]
    counts: Counts,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "UPPERCASE")]
struct Counts {
    pending: u64,
    upheld: u64,
    overturned: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Appeal {
    id: String,
    reason: String,
    created_at: String,
    entity_type: Option<String>,
    appeal_text: Option<String>,
    appealed_at: Option<String>,
    appeal_note: Option<String>,
    #[serde(default)]
    user: Who,
    #[serde(default)]
    issued_by: Who,
    decided_by: Option<Who>,
}

#[derive(Deserialize)]
struct Reviews {
    items: Vec<Review>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    kind: String,
    title: Option<String>,
    #[serde(default)]
    author: Who,
    removed_at: String,
    review_requested_at: Option<String>,
    review_note: Option<String>,
    review_decided_at: Option<String>,
    outcome: Option<String>,
}

fn view_of(address: &Address) -> &'static str {
    match address.query("view") {
        Some("UPHELD") => "UPHELD",
        Some("OVERTURNED") => "OVERTURNED",
        Some("REMOVALS") => "REMOVALS",
        _ => "PENDING",
    }
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let view = view_of(address);
    if view == "REMOVALS" {
        // The strikes' counts are on the tabs whichever is open.
        desk::asks([
            "/api/admin/appeals?status=PENDING".to_owned(),
            "/api/admin/removal-reviews?status=pending".to_owned(),
            "/api/admin/removal-reviews?status=decided".to_owned(),
        ])
    } else {
        desk::asks([href("/api/admin/appeals", &[("status", Some(view))])])
    }
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let view = view_of(address);
    let queue = answers.found::<Queue>(1);
    let counts = queue.as_ref().map(|q| &q.counts);
    let count = |of: fn(&Counts) -> u64| counts.map(of);
    let tabs = desk::tabs(
        t.s("appeals-queue", "Strike Appeals"),
        "/admin/appeals",
        "view",
        view,
        vec![
            ("PENDING", t.s("appeals-pending", "Pending").to_owned(), count(|c| c.pending)),
            ("OVERTURNED", t.s("appeals-overturned", "Overturned").to_owned(), count(|c| c.overturned)),
            ("UPHELD", t.s("appeals-upheld", "Upheld").to_owned(), count(|c| c.upheld)),
            ("REMOVALS", t.s("appeals-removal-reviews", "Removal reviews").to_owned(), None),
        ],
    );
    let body = if view == "REMOVALS" {
        removals(answers)
    } else {
        match queue {
            None => desk::trouble(),
            Some(q) if q.items.is_empty() => desk::empty(t.s("appeals-empty", "No appeals here. The queue is clear.")),
            Some(q) => strikes(q.items, view == "PENDING"),
        }
    };
    let frame = Frame::of("/admin/appeals").title(t.s("appeals-queue", "Strike Appeals")).about(t.s(
        "appeals-queue-description",
        "Users contesting a strike. Overturning removes the strike and lifts any ban it triggered.",
    ));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn strikes(items: Vec<Appeal>, pending: bool) -> AnyView {
    let t = use_t("admin");
    let rows = items
        .into_iter()
        .map(|a| {
            let to = ["/api/admin/appeals/", &segment(&a.id)].concat();
            let note_label = t.s("decision-note", "Decision note");
            let decide = pending.then(|| {
                view! {
                    <div class="dk-rows__what" data-fields="">
                        <textarea
                            name="note"
                            rows="2"
                            maxlength="1000"
                            aria-label=note_label
                            placeholder=t.s("decision-note-placeholder", "Optional note — the user sees this verbatim.")
                        ></textarea>
                        <div class="dk-rows__do">
                            {Act::post(t.s("overturn", "Overturn strike"), to.clone())
                                .body(json!({ "action": "overturn" }))
                                .done(t.s("appeal-overturned-toast", "Strike removed."))
                                .view()}
                            {Act::post(t.s("uphold", "Uphold strike"), to.clone())
                                .body(json!({ "action": "uphold" }))
                                .done(t.s("appeal-upheld-toast", "Strike upheld."))
                                .danger()
                                .view()}
                        </div>
                    </div>
                }
            });
            let quoted = |label: &'static str, text: Option<String>| {
                text.filter(|s| !s.is_empty()).map(|text| {
                    view! { <div class="dk-quote"><b class="dk-note">{label}</b><div dir="auto">{text}</div></div> }
                })
            };
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="dk-line">
                            {desk::badge(t.s("strike", "Strike"), Tone::Bad)}
                            {a.entity_type.map(|kind| desk::badge(kind, Tone::Plain))}
                            <span class="dk-note">
                                {t.s("issued-by", "issued by")} " " <b>{a.issued_by.said()}</b> " · " {desk::when(&a.created_at)}
                            </span>
                            {a.appealed_at.map(|at| {
                                view! {
                                    <span class="dk-note">
                                        {t.s("desk-appealed", "appealed")} " " {desk::when(&at)}
                                    </span>
                                }
                            })}
                        </p>
                        <p dir="auto">{a.reason}</p>
                        <p class="dk-line">
                            {desk::who(&a.user)}
                            {a.decided_by.map(|by| {
                                view! { <span class="dk-note">{t.s("decided-by", "decided by")} " " <b>{by.said()}</b></span> }
                            })}
                        </p>
                        {quoted(t.s("user-appeal", "User's appeal"), a.appeal_text)}
                        {(!pending).then(|| quoted(note_label, a.appeal_note)).flatten()}
                    </div>
                    {decide}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="dk-rows">{rows}</ul> }.into_any()
}

fn removals(answers: &Answers) -> AnyView {
    let t = use_t("removal-appeals");
    let title = |r: &Review| {
        let kind = kinds::said(&r.kind);
        r.title.clone().map_or_else(|| kind.clone(), |title| format!("{kind}: {title}"))
    };
    let waiting = match answers.found::<Reviews>(2) {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => desk::empty(t.s("admin-empty", "No second looks are waiting.")),
        Some(of) => {
            let rows = of
                .items
                .iter()
                .map(|r| {
                    let to = ["/api/admin/removal-reviews/", &segment(&r.id)].concat();
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p dir="auto"><b>{title(r)}</b></p>
                                <p class="dk-line dk-note">
                                    {desk::who(&r.author)}
                                    <span>{t.s("admin-removed", "removed")} " " {desk::when(&r.removed_at)}</span>
                                    <span>
                                        {t.s("admin-asked", "asked")} " " {desk::when_or(r.review_requested_at.as_deref())}
                                    </span>
                                </p>
                                {r.review_note.clone().map(|note| view! { <p class="dk-quote" dir="auto">{note}</p> })}
                            </div>
                            <div class="dk-rows__do">
                                {Act::post(t.s("admin-restore", "Restore"), to.clone())
                                    .body(json!({ "action": "restore" }))
                                    .done(t.s("admin-restored-toast", "Restored. The member was told."))
                                    .view()}
                                {Act::post(t.s("admin-uphold", "Uphold removal"), to)
                                    .body(json!({ "action": "uphold" }))
                                    .done(t.s("admin-upheld-toast", "Removal upheld. The member was told."))
                                    .view()}
                            </div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let decided = answers.found::<Reviews>(3).filter(|of| !of.items.is_empty()).map(|of| {
        let rows = of
            .items
            .iter()
            .map(|r| {
                let outcome = if r.outcome.as_deref() == Some("restored") {
                    desk::badge(t.s("admin-outcome-restored", "Restored"), Tone::Good)
                } else {
                    desk::badge(t.s("admin-outcome-upheld", "Upheld"), Tone::Plain)
                };
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <p dir="auto">{title(r)}</p>
                            <p class="dk-line dk-note">
                                {desk::who(&r.author)}
                                {r.review_decided_at.as_deref().map(desk::when)}
                            </p>
                        </div>
                        {outcome}
                    </li>
                }
            })
            .collect_view();
        desk::section(t.s("admin-decided", "Decided"), view! { <ul class="dk-rows">{rows}</ul> })
    });
    view! { {desk::section(t.s("admin-waiting", "Waiting for a decision"), waiting)} {decided} }.into_any()
}
