//! /trash (`components/trash/TrashPanel.tsx`, `BulkCleanupPanel.tsx`): what was deleted, restored or removed for good,
//! and clearing out in bulk. What the cleanup's form does is in `browser/desk_bulk.rs`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::settings;
use super::settings_acts::{Act, acts, empty, encoded, more, signed_out, unread};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::link::localized;
use crate::viewer::use_user;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Item {
    kind: String,
    id: String,
    excerpt: String,
    deleted_at: String,
    days_remaining: i64,
    restorable: bool,
    reason: Option<String>,
    image_count: usize,
    post_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bin {
    items: Vec<Item>,
    next_cursor: Option<String>,
    #[serde(default)]
    window_days: usize,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Operation {
    id: String,
    kind: String,
    status: String,
    total: u64,
    processed: u64,
    error: Option<String>,
    reclaims: u64,
}

#[derive(Deserialize)]
struct Operations {
    operations: Vec<Operation>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Gate {
    required_tier_label: Option<String>,
    upgrade_href: Option<String>,
}

fn kind(address: &Address) -> &'static str {
    match address.query("kind") {
        Some("post") => "post",
        Some("comment") => "comment",
        _ => "",
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    let kind = Some(kind(address)).filter(|k| !k.is_empty());
    let mut asks = vec![href("/api/trash", &[("kind", kind), ("cursor", address.query("cursor"))])];
    if address.query("cursor").is_none() {
        asks.push("/api/bulk".to_owned());
    }
    asks
}

/// Why the server refuses (`RestoreRefusal`).
const REASONS: [&str; 7] =
    ["not-found", "not-owner", "not-deleted", "moderated", "expired", "parent-missing", "parent-deleted"];

fn refused(t: T, reason: &str) -> &'static str {
    match reason {
        "not-found" => {
            t.s("trash-reason-purged", "This is no longer in the database. It has already been permanently deleted.")
        }
        "not-owner" => t.s("trash-reason-not-owner", "This is not yours to restore."),
        "not-deleted" => t.s("trash-reason-not-deleted", "This is not deleted, so there is nothing to restore."),
        "moderated" => t.s("trash-reason-moderated", "This was removed by a moderator and cannot be restored."),
        "expired" => t.s("trash-reason-expired", "The recovery window for this has passed."),
        "parent-missing" => t.s("trash-reason-parent-missing", "The post this replied to no longer exists."),
        _ => t.s("trash-reason-parent-deleted", "The post this replied to is also deleted. Restore that one first."),
    }
}

fn item(t: T, row: Item) -> impl IntoView {
    let post = row.kind == "post";
    let what = if post { t.s("trash-kind-post", "Post") } else { t.s("trash-kind-comment", "Comment") };
    let text = if row.excerpt.is_empty() {
        t.s("trash-no-text", "(no text — media or poll only)").to_owned()
    } else {
        row.excerpt
    };
    let left = if row.days_remaining > 0 {
        t.count("trash-days-left", "{{count}} day left", "{{count}} days left", row.days_remaining as usize)
            .into_owned()
    } else {
        t.s("trash-expired", "Recovery window passed").to_owned()
    };
    let day = Moment::read(&row.deleted_at).map(|m| m.day(Day::Medium)).unwrap_or_default();
    let deleted = t.with("trash-deleted-on", "Deleted {{date}}", &[("date", &day)]).into_owned();
    let id = encoded(&row.id);
    let short: String = text.chars().take(40).collect();
    let restore = Act {
        at: "POST /api/trash/restore".to_owned(),
        body: Some(json!({ "kind": row.kind, "id": row.id })),
        label: t.s("trash-restore", "Restore"),
        aria: Some([t.s("trash-restore", "Restore"), ": ", &short].concat()),
        done: Some(t.s("trash-restored-toast", "Restored").to_owned()),
        fail: Some(t.s("trash-restore-failed", "Could not restore that.")),
        key: ["restore-", &row.id].concat(),
        disabled: !row.restorable,
        ..Act::default()
    };
    let purge = Act {
        at: ["DELETE /api/trash/", &row.kind, "/", &id].concat(),
        label: t.s("trash-purge", "Delete forever"),
        aria: Some([t.s("trash-purge", "Delete forever"), ": ", &short].concat()),
        ask: Some((
            t.s("trash-purge-confirm-title", "Delete this forever?").to_owned(),
            Some(
                t.s(
                    "trash-purge-confirm-body",
                    "This removes it from the database along with any attached images. It cannot be undone.",
                )
                .to_owned(),
            ),
            t.s("trash-purge", "Delete forever"),
        )),
        done: Some(t.s("trash-purged-toast", "Deleted permanently").to_owned()),
        fail: Some(t.s("trash-purge-failed", "Could not delete that.")),
        key: ["purge-", &row.id].concat(),
        class: crate::ui::button::GHOST_SM,
        ..Act::default()
    };
    let thread = row.post_id.filter(|_| !post).map(|post| ["/thread/", &encoded(&post)].concat());
    view! {
        <li class="desk-item">
            <span class="desk-item__text" dir="auto">{text}</span>
            <span class="desk-item__meta">
                <b>{what}</b>" · "{left}" · "{deleted}
                {(post && row.image_count > 0).then(|| {
                    let images = t.count("trash-images", "{{count}} image", "{{count}} images", row.image_count);
                    view! { " · " {images.into_owned()} }
                })}
                {thread.map(|to| view! { " · " <a href=localized(&to)>{t.s("trash-view-thread", "View thread")}</a> })}
            </span>
            {(!row.restorable)
                .then_some(row.reason)
                .flatten()
                .map(|reason| view! { <span class="desk-item__text">{refused(t, &reason)}</span> })}
            <span class="desk-item__do">
                {restore.view()}
                {purge.view()}
                <span class="desk-row__said" role="status" data-said=""></span>
            </span>
        </li>
    }
}

fn bin(address: &Address, answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("settings-content");
    let filter = kind(address);
    let after = address.query("cursor").is_some();
    let found = answers.found::<Bin>(0);
    let list = match found {
        None => view! { {unread(t.s("trash-error-title", "Could not load the bin"))} }.into_any(),
        Some(page) if page.items.is_empty() => {
            let words = t.s("trash-empty-body", "Posts and comments you delete will show up here so you can undo it.");
            view! { {empty(t.s("trash-empty-title", "Nothing deleted"), Some(words))} }.into_any()
        }
        Some(page) => {
            let days = page.window_days;
            let note = (days > 0 && !after).then(|| {
                let words = t.count(
                    "trash-window-note",
                    "Posts and comments you delete stay here for {{count}} day, then go for good.",
                    "Posts and comments you delete stay here for {{count}} days, then go for good.",
                    days,
                );
                view! { <p class="desk-note">{words.into_owned()}</p> }
            });
            let next = page.next_cursor.map(|cursor| {
                let kind = Some(filter).filter(|k| !k.is_empty());
                let query = [("kind", kind), ("cursor", Some(cursor.as_str()))];
                more(href("/api/rs/desk-trash", &query), t.s("trash-load-more", "Load more"))
            });
            // What a press says when it is refused, by the answer's `reason`.
            let reasons: serde_json::Map<String, Value> =
                REASONS.iter().map(|reason| ((*reason).to_owned(), refused(t, reason).into())).collect();
            view! {
                {note}
                <ul class="desk-list" data-reasons=Value::Object(reasons).to_string()>{page.items.into_iter().map(|row| item(t, row)).collect_view()}</ul>
                {next}
            }
            .into_any()
        }
    };
    if after {
        return view! { <div data-pages="">{list}</div> }.into_any();
    }
    let tabs = [
        ("", t.s("trash-filter-all", "All"), "/trash"),
        ("post", t.s("trash-filter-posts", "Posts"), "/trash?kind=post"),
        ("comment", t.s("trash-filter-comments", "Comments"), "/trash?kind=comment"),
    ]
    .map(|(id, label, to)| {
        view! { <a class="desk-tab" href=localized(to) aria-current=(id == filter).then_some("page")>{label}</a> }
    });
    view! {
        <nav class="desk-tabs" aria-label=t.s("trash-filter-label", "Filter deleted content")>{tabs}</nav>
        <section class="desk-module" aria-labelledby="desk-m-bin" data-pages="">
            <h2 id="desk-m-bin" class="desk-module__name">{t.s("trash-heading", "Recently deleted")}</h2>
            {list}
        </section>
        {cleanup(answers)}
    }
    .into_any()
}

/* ── Bulk cleanup ────────────────────────────────────────────────────────── */

/// The kinds, in React's order, with the filters each can honour (`FILTER_SUPPORT`).
const KINDS: [(&str, &str); 7] = [
    ("delete-posts", "olderThanDays before maxLikes onlyReplies tag"),
    ("delete-comments", "olderThanDays before maxLikes onlyReplies"),
    ("unfollow", "olderThanDays before"),
    ("clear-history", "olderThanDays before"),
    ("clear-bookmarks", "olderThanDays before"),
    ("unlike-posts", "olderThanDays before"),
    ("delete-reposts", "olderThanDays before"),
];

struct Kind {
    label: &'static str,
    blurb: &'static str,
    unit: &'static str,
}

fn copy(id: &str) -> Kind {
    let t = use_t("settings-content");
    let d = use_t("bulk-durable");
    let binned = "Soft-deleted, so everything lands in the bin above and can be restored.";
    let (label, blurb, unit) = match id {
        "delete-posts" => (
            t.s("bulk-kind-delete-posts", "Delete posts"),
            t.s("bulk-kind-delete-posts-blurb", binned),
            t.s("bulk-unit-posts", "posts"),
        ),
        "delete-comments" => (
            t.s("bulk-kind-delete-comments", "Delete comments"),
            t.s("bulk-kind-delete-comments-blurb", binned),
            t.s("bulk-unit-comments", "comments"),
        ),
        "unfollow" => (
            t.s("bulk-kind-unfollow", "Unfollow accounts"),
            t.s("bulk-kind-unfollow-blurb", "Permanent. Unfollowing cannot be undone from the bin."),
            t.s("bulk-unit-accounts", "accounts"),
        ),
        "clear-history" => (
            t.s("bulk-kind-clear-history", "Clear watch history"),
            t.s("bulk-kind-clear-history-blurb", "Permanent. History rows are removed outright."),
            t.s("bulk-unit-entries", "entries"),
        ),
        "clear-bookmarks" => (
            t.s("bulk-kind-clear-bookmarks", "Clear bookmarks"),
            t.s("bulk-kind-clear-bookmarks-blurb", "Permanent. The posts themselves are untouched."),
            t.s("bulk-unit-bookmarks", "bookmarks"),
        ),
        "unlike-posts" => (
            d.s("kind-unlike-posts", "Remove likes"),
            d.s(
                "kind-unlike-posts-blurb",
                "Permanent. There is no bin for likes, so this cannot be undone. Each post’s like count goes down by one.",
            ),
            d.s("unit-likes", "likes"),
        ),
        _ => (
            d.s("kind-delete-reposts", "Remove reposts"),
            d.s(
                "kind-delete-reposts-blurb",
                "Permanent. There is no bin for reposts, so this cannot be undone. Each post’s repost count goes down by one.",
            ),
            d.s("unit-reposts", "reposts"),
        ),
    };
    Kind { label, blurb, unit }
}

fn status(id: &str) -> &'static str {
    let t = use_t("settings-content");
    match id {
        "PENDING" => t.s("bulk-status-pending", "Queued"),
        "RUNNING" => t.s("bulk-status-running", "Running"),
        "DONE" => t.s("bulk-status-done", "Finished"),
        "CANCELLED" => t.s("bulk-status-cancelled", "Cancelled"),
        _ => t.s("bulk-status-failed", "Failed"),
    }
}

fn done(status: &str) -> bool {
    matches!(status, "DONE" | "CANCELLED" | "FAILED")
}

fn upsell(t: T, gate: Gate) -> impl IntoView {
    let tier = gate.required_tier_label.unwrap_or_else(|| "Pro".to_owned());
    let words = t.with("bulk-upgrade-body", "Bulk cleanup is a {{tier}} feature.", &[("tier", &tier)]).into_owned();
    view! {
        <p class="desk-note">{words}</p>
        {gate.upgrade_href.map(|to| {
            view! {
                <p class="desk-item">
                    <a class=crate::ui::button::DEFAULT href=localized(&to)>{t.s("bulk-upgrade-cta", "See membership")}</a>
                </p>
            }
        })}
    }
}

fn operations(t: T, found: Vec<Operation>) -> impl IntoView {
    let d = use_t("bulk-durable");
    let (history, active): (Vec<_>, Vec<_>) = found.into_iter().partition(|op| done(&op.status));
    let current = active.into_iter().next().map(|op| {
        let part = (op.processed * 100).checked_div(op.total).map_or(100, |p| p.min(100));
        let count = d
            .with("progress-count", "{{processed}} of {{total}}", &[("processed", &op.processed), ("total", &op.total)])
            .into_owned();
        let stop = Act {
            at: ["DELETE /api/bulk/", &encoded(&op.id)].concat(),
            label: t.s("bulk-cancel-cta", "Stop"),
            done: Some(t.s("bulk-cancelled-toast", "Stopping…").to_owned()),
            fail: Some(t.s("bulk-cancel-failed", "Could not stop it.")),
            key: "stop".to_owned(),
            ..Act::default()
        };
        view! {
            <div class="desk-item" data-poll="">
                <span class="desk-row__text">
                    <span class="desk-row__name">{copy(&op.kind).label}</span>
                    <span class="desk-item__meta">{status(&op.status)}" · "{count}</span>
                    {(op.reclaims > 0)
                        .then(|| view! { <span class="desk-item__meta">{d.s("resuming-line", "Resuming after a restart")}</span> })}
                </span>
                <span class="desk-item__do">{stop.view()}</span>
                <span
                    class="desk-meter"
                    role="progressbar"
                    aria-valuemin="0"
                    aria-valuemax="100"
                    aria-valuenow=part.to_string()
                    aria-label=t.s("bulk-progress-label", "Cleanup progress")
                >
                    <i style=["transform:scaleX(calc(", &part.to_string(), "/100))"].concat()></i>
                </span>
            </div>
        }
    });
    let past = (!history.is_empty()).then(|| {
        let rows = history
            .into_iter()
            .map(|op| {
                let processed = t.count("bulk-history-processed", "{{count}} processed", "{{count}} processed", op.processed as usize);
                let restarted = op.status == "FAILED" && op.error.as_deref() == Some("Stopped after repeated restarts");
                view! {
                    <li class="desk-item">
                        <span class="desk-row__name">{copy(&op.kind).label}</span>
                        <span class="desk-item__meta">{processed.into_owned()}" · "<b>{status(&op.status)}</b></span>
                        {restarted.then(|| {
                            view! {
                                <span class="desk-item__text">
                                    {d.s("failed-repeated-restarts", "Stopped after repeated restarts. Start it again to finish.")}
                                </span>
                            }
                        })}
                    </li>
                }
            })
            .collect_view();
        view! {
            <h3 class="desk-sub">{t.s("bulk-history-heading", "Recent cleanups")}</h3>
            <ul class="desk-list">{rows}</ul>
        }
    });
    view! { {current}{past} }
}

fn cleanup(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("settings-content");
    let heading = t.s("bulk-heading", "Bulk cleanup");
    let note = t.s("bulk-preview-first", "You always see an exact count and ten examples first.");
    let answer = answers.0.get(1);
    let body = match answer {
        // Not a member's plan.
        Some(answer) if answer.status == 402 => {
            let gate = serde_json::from_slice::<Gate>(&answer.body).unwrap_or_default();
            view! { {upsell(t, gate)} }.into_any()
        }
        _ => match answers.found::<Operations>(1) {
            None => view! { {unread(t.s("bulk-list-error-title", "Could not load your cleanups"))} }.into_any(),
            Some(found) => {
                let running = found.operations.iter().any(|op| !done(&op.status));
                view! { {form(t, running)}{operations(t, found.operations)} }.into_any()
            }
        },
    };
    view! {
        <section class="desk-module" aria-labelledby="desk-m-bulk">
            <h2 id="desk-m-bulk" class="desk-module__name">{heading}</h2>
            <p class="desk-note">{note}</p>
            {body}
        </section>
    }
}

fn field(name: &'static str, label: &'static str, control: impl IntoView) -> impl IntoView {
    let kinds: Vec<&str> =
        KINDS.iter().filter(|(_, fields)| fields.split(' ').any(|f| f == name)).map(|(id, _)| *id).collect();
    let shown = kinds.contains(&KINDS[0].0);
    view! {
        <label class="desk-field" data-for=kinds.join(" ") hidden=(!shown).then_some("")>
            <span>{label}</span>
            {control}
        </label>
    }
}

fn form(t: T, running: bool) -> impl IntoView {
    let any = t.s("bulk-any", "Any");
    let options = KINDS
        .iter()
        .map(|(id, _)| {
            let k = copy(id);
            view! { <option value=*id data-blurb=k.blurb data-unit=k.unit>{k.label}</option> }
        })
        .collect_view();
    let count =
        t.with("bulk-preview-count", "{{count}} {{unit}} match this filter", &[("count", &"%n"), ("unit", &"%u")]);
    let ask = t.with("bulk-confirm-title", "Process {{count}} {{unit}}?", &[("count", &"%n"), ("unit", &"%u")]);
    let ignored = t.with("bulk-dropped-filters", "Ignored for this operation: {{fields}}", &[("fields", &"%s")]);
    let words: Value = json!({
        "count": count,
        "ask": ask,
        "ignored": ignored,
        "run": t.s("bulk-run-cta", "Run cleanup"),
        "ok": t.s("bulk-confirm-run", "Run it"),
        "started": t.s("bulk-started-toast", "Started. You can leave this page."),
        "previewFailed": t.s("bulk-preview-failed", "Could not build a preview."),
        "startFailed": t.s("bulk-start-failed", "Could not start that."),
    });
    let replies = t.s("bulk-replies-posts-label", "Thread follow-ups only");
    view! {
        <form class="desk-bulk" data-bulk=words.to_string()>
            <label class="desk-field">
                <span>{t.s("bulk-kind-label", "What to clean")}</span>
                <select class="desk-select" name="kind" data-key="bulk-kind">{options}</select>
            </label>
            <p class="desk-note" data-bulk-blurb="">{copy(KINDS[0].0).blurb}</p>
            <div class="desk-fields">
                {field(
                    "olderThanDays",
                    t.s("bulk-older-label", "Older than (days)"),
                    view! { <input class="desk-input desk-input--plain" type="number" min="0" inputmode="numeric" name="olderThanDays" placeholder=any /> },
                )}
                {field(
                    "before",
                    t.s("bulk-before-label", "Created before"),
                    view! { <input class="desk-input desk-input--plain" type="date" name="before" /> },
                )}
                {field(
                    "maxLikes",
                    t.s("bulk-likes-label", "At most this many likes"),
                    view! { <input class="desk-input desk-input--plain" type="number" min="0" inputmode="numeric" name="maxLikes" placeholder=any /> },
                )}
                {field(
                    "tag",
                    t.s("bulk-tag-label", "Hashtag"),
                    view! { <input class="desk-input desk-input--plain" type="text" name="tag" placeholder=any /> },
                )}
                {field("onlyReplies", replies, view! { <input class="desk-check" type="checkbox" name="onlyReplies" /> })}
            </div>
            <p class="desk-item">
                <button type="submit" class=crate::ui::button::DEFAULT disabled=running data-key="bulk-preview">
                    {t.s("bulk-preview-cta", "Preview matches")}
                </button>
            </p>
            <div data-bulk-out="" role="status"></div>
        </form>
    }
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("settings-content");
    let body = match use_user() {
        None => {
            view! { {signed_out(t.s("trash-signed-out", "Sign in to see your deleted content"), "/trash")} }.into_any()
        }
        Some(_) => view! { {acts("/api/rs/desk-trash", bin(address, answers))} }.into_any(),
    };
    settings::private("/trash", settings::page("trash", t.s("trash-page-title", "Trash"), body))
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    drawn(bin(address, answers))
}
