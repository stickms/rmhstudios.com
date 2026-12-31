//! /admin/lookup (`lookup.tsx`, `LookupBatch.tsx`, `LookupResults.tsx`): paste ids, handles, e-mail addresses or
//! links. Every lookup is a `POST` the script sends and draws (`browser/admin_lookup.rs`), so that an e-mail address
//! is never in an address. Only one handle, id or link is written to `?q=`, to be shared.

use leptos::prelude::*;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame};
use crate::address::Address;
use crate::i18n::use_t;

pub(in super::super) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks([])
}

/// Everything the script says about a result.
fn words() -> String {
    let t = use_t("admin-lookup");
    let b = use_t("admin-batch-lookup");
    json!({
        "count_one": b.s("result-count_one", "{{count}} item looked up"),
        "count": b.s("result-count_other", "{{count}} items looked up"),
        "items_one": b.s("item-count_one", "{{count}} item"),
        "items": b.s("item-count_other", "{{count}} items"),
        "tooMany": b.with("too-many", "At most {{max}} items", &[("max", &50)]),
        "copyTitle": b.s("copy-title", "Copy these results:"),
        "copied": b.s("copied", "Copied"),
        "copy": b.s("copy-results", "Copy results"),
        "loading": b.s("loading", "Looking up"),
        "failed": b.s("error-title", "The lookup failed"),
        "failedAbout": b.s("error-description", "Try again in a moment."),
        "ambiguous": b.s("ambiguous_other", "Matches {{count}} things"),
        "error": b.s("item-failed", "This item could not be looked up"),
        "foreign-link": t.s("foreign-link", "Not a link to this site"),
        "unknown-path": t.s("unknown-path", "No page with that address"),
        "unrecognised": t.s("unrecognised-title", "Not something to look up"),
        "not-found": t.s("nothing-found", "Nothing found"),
        "public": t.s("link-public", "Public page"),
        "audit": t.s("link-audit", "Audit log for this target"),
        "related": t.s("link-related", "Look up what it points at"),
        "sweep": use_t("admin-spam-sweep").s("link-sweep", "Sweep content"),
        "users": t.s("link-admin-users", "Open in Users"),
        "reports": t.s("link-admin-reports", "Open in Reports"),
        "builds": t.s("link-admin-builds", "Open in Builds"),
        "blog": t.s("link-admin-blog", "Open in Blog"),
        "library": t.s("link-admin-library", "Open in Library"),
        "outbox": t.s("link-admin-outbox", "Open in Outbox"),
        "kinds": {
            "user": t.s("kind-user", "User"),
            "post": t.s("kind-post", "Post"),
            "comment": t.s("kind-comment", "Comment"),
            "community": t.s("kind-community", "Community"),
            "event": t.s("kind-event", "Event"),
            "tournament": t.s("kind-tournament", "Tournament"),
            "build": t.s("kind-build", "Build"),
            "replay": t.s("kind-replay", "Replay"),
            "report": t.s("kind-report", "Report"),
            "note": t.s("kind-note", "Moderator note, subject"),
            "outbox": t.s("kind-outbox", "Outbox event"),
            "jam": t.s("kind-jam", "Jam"),
            "library": t.s("kind-library", "Library document"),
            "news": t.s("kind-news", "News story"),
            "blog": t.s("kind-blog", "Log"),
        },
        "states": {
            "deleted": t.s("state-deleted", "Deleted"),
            "banned": t.s("state-banned", "Banned until"),
            "hidden": t.s("state-hidden", "Hidden"),
            "private": t.s("state-private", "Private"),
            "unlisted": t.s("state-unlisted", "Unlisted"),
            "cancelled": t.s("state-cancelled", "Cancelled"),
            "draft": t.s("state-draft", "Not published"),
            "bot": t.s("state-bot", "Bot account"),
            "admin": t.s("state-admin", "Admin"),
            "reported": t.s("state-reported", "Reported"),
            "pending": t.s("state-pending", "Pending"),
            "resolved": t.s("state-resolved", "Decided"),
            "withdrawn": t.s("state-withdrawn", "Withdrawn"),
            "dead": t.s("state-dead", "Gave up delivering"),
            "delivered": t.s("state-delivered", "Delivered"),
            "expired": t.s("state-expired", "Expired"),
        },
    })
    .to_string()
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-lookup");
    let b = use_t("admin-batch-lookup");
    // An old link may carry an e-mail address: it is not drawn anywhere; the script takes it out of the address.
    let q = address.query("q").map(str::trim).filter(|q| !q.find('@').is_some_and(|at| at > 0)).unwrap_or_default();
    let label = b.s("field-label", "Ids, handles, e-mail addresses or links, one per line");
    let body = view! {
        <form class="dk-form" data-batch="" data-words=words()>
            <label class="dk-field">
                <span>{label}</span>
                <textarea
                    name="items"
                    rows="4"
                    dir="ltr"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    required=""
                >
                    {q.to_owned()}
                </textarea>
            </label>
            <p class="dk-note" data-batch-count="" role="status"></p>
            <p class="dk-note">{b.with("hint", "One per line, up to {{max}}.", &[("max", &50)]).into_owned()}</p>
            <button type="submit" class="dk-btn dk-btn--primary">{b.s("submit", "Look up")}</button>
        </form>
        <div class="dk-section" data-batch-out="" aria-live="polite"></div>
    };
    let frame = Frame::of("/admin/lookup").title(t.s("page-title", "Lookup")).about(t.s(
        "page-description",
        "Paste an id, a handle, an e-mail address or a link to find what it is, its state and the tools that act on it.",
    ));
    desk::page(address, answers, frame, body)
}
