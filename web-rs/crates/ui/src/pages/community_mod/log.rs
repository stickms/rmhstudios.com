//! The moderation log (`ModLog.tsx`): every action, newest first, filtered and exported.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Here, answer, link_button, nothing};
use crate::address::segment;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::pages::Answers;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
struct Who {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    action: String,
    actor: Option<Who>,
    target_user: Option<Who>,
    target_type: Option<String>,
    #[serde(default)]
    detail: Option<Value>,
    rule_title: Option<String>,
    reason: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    entries: Vec<Entry>,
    next_cursor: Option<String>,
    #[serde(default)]
    moderators: Vec<Who>,
}

pub(super) fn log(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("community-modlog");
    let address = here.address;
    let group = address.query("group").filter(|g| ["content", "members", "settings"].contains(g)).unwrap_or("all");
    let actor = address.query("actor").unwrap_or_default().to_owned();
    let found = answer::<Log>(answers, 0);
    let narrowed = |group: &str, actor: &str| {
        let mut more = String::new();
        if group != "all" {
            more = ["&group=", group].concat();
        }
        if !actor.is_empty() {
            more = [&more, "&actor=", &segment(actor)].concat();
        }
        here.view(&more)
    };
    let groups = [
        ("all", t.s("group-all", "All")),
        ("content", t.s("group-content", "Content")),
        ("members", t.s("group-members", "Members")),
        ("settings", t.s("group-settings", "Settings")),
    ]
    .into_iter()
    .map(|(id, label)| link_button(narrowed(id, &actor), id == group, label))
    .collect_view();
    let export = ["/api/communities/", &segment(&here.ctx.slug), "/modlog/export"].concat();
    let moderators = found.as_ref().map(|log| {
        log.moderators
            .iter()
            .map(|m| {
                let label = m.name.clone().or_else(|| m.handle.clone()).unwrap_or_else(|| m.id.clone());
                view! { <option value=m.id.clone() selected=m.id == actor>{label}</option> }
            })
            .collect_view()
    });
    let list = match found {
        None => view! {
            <div class="md-head">
                <p class="md-failed" role="alert">{t.s("load-error", "Couldn't load the moderation log.")}</p>
                <a class="md-seg" href=narrowed(group, &actor) data-native="">{t.s("retry", "Try again")}</a>
            </div>
        }
        .into_any(),
        Some(log) if log.entries.is_empty() => nothing(t.s("empty", "No actions yet"), None),
        Some(log) => {
            let more = log.next_cursor.map(|cursor| {
                let next = [&narrowed(group, &actor).replace("#mod", ""), "&cursor=", &segment(&cursor)].concat();
                view! {
                    <p data-more="">
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="default"
                            class=Variant::Default.class(Size::Sm)
                            data-act="more"
                            data-next=next
                        >
                            {t.s("load-more", "Load more")}
                        </button>
                    </p>
                }
            });
            let rows = log.entries.into_iter().map(row).collect_view();
            view! {
                <ul class="md-rows" data-log="">{rows}</ul>
                {more}
            }
            .into_any()
        }
    };
    view! {
        <div class="md-head">
            <nav class="md-segs" aria-label=t.s("filter-group", "Filter by kind of action")>{groups}</nav>
            <select
                data-slot="select"
                class="md-field"
                data-actor=""
                data-base=narrowed(group, "").replace("#mod", "")
                aria-label=t.s("filter-moderator", "Filter by moderator")
            >
                <option value="">{t.s("all-moderators", "All moderators")}</option>
                {moderators}
            </select>
            <a
                data-slot="button"
                data-variant="default"
                class=Variant::Default.class(Size::Sm)
                href=export
                download=""
                data-native=""
            >
                {t.s("export", "Export CSV")}
            </a>
        </div>
        {list}
    }
    .into_any()
}

fn row(entry: Entry) -> AnyView {
    let t = use_t("community-modlog");
    let about_member = matches!(
        entry.action.as_str(),
        "member_removed"
            | "member_banned"
            | "member_timed_out"
            | "ban_lifted"
            | "note_deleted"
            | "member_role_changed"
            | "ownership_transferred"
            | "join_request_approved"
            | "join_request_denied"
    );
    let profile = entry.target_user.as_ref().and_then(|u| u.handle.as_ref()).filter(|_| about_member).map(|handle| {
        let to = crate::link::localized(&["/u/", &segment(handle)].concat());
        view! { " " <a class="md-link t-meta" href=to>{t.s("view-profile", "View profile")}</a> }
    });
    let said = sentence(&entry);
    let rule = entry.rule_title.filter(|r| !r.is_empty()).map(|title| {
        view! { <p class="t-meta">{t.with("rule", "Rule: {{title}}", &[("title", &title)]).into_owned()}</p> }
    });
    let reason = entry.reason.filter(|r| !r.is_empty()).map(|reason| {
        view! { <p class="t-meta">{t.with("reason", "Reason: {{reason}}", &[("reason", &reason)]).into_owned()}</p> }
    });
    let at = Moment::read(&entry.created_at);
    view! {
        <li class="md-row">
            <p>{said} {profile}</p>
            {rule}
            {reason}
            <p class="t-meta">
                <time datetime=entry.created_at data-ago="" data-titled="">
                    {at.map(|at| at.day(crate::dates::Day::Short))}
                </time>
            </p>
        </li>
    }
    .into_any()
}

/// The sentence for one row, built from its action code (never stored as English).
fn sentence(e: &Entry) -> String {
    let t = use_t("community-modlog");
    let gone = || t.s("deleted-member", "a deleted member").to_owned();
    let actor = e.actor.as_ref().and_then(|a| a.name.clone().or_else(|| a.handle.clone())).unwrap_or_else(gone);
    let target = match &e.target_user {
        Some(u) => match &u.handle {
            Some(handle) => ["@", handle].concat(),
            None => u.name.clone().unwrap_or_default(),
        },
        None => gone(),
    };
    let detail =
        |key: &str| e.detail.as_ref().and_then(|d| d.get(key)).and_then(Value::as_str).unwrap_or_default().to_owned();
    let comment = e.target_type.as_deref() == Some("comment");
    let by = |key: &str, english: &'static str| {
        t.with(key, english, &[("actor", &actor), ("target", &target), ("name", &detail("name"))]).into_owned()
    };
    let named = detail("name");
    let page = detail("slug");
    match e.action.as_str() {
        "content_removed" if comment => by("a-comment-removed", "{{actor}} removed a comment"),
        "content_removed" => by("a-post-removed", "{{actor}} removed a post"),
        "content_approved" if comment => by("a-comment-approved", "{{actor}} approved a comment"),
        "content_approved" => by("a-post-approved", "{{actor}} approved a post"),
        "announcement_posted" => by("announcement-posted", "{{actor}} posted an announcement"),
        "announcement_removed" => by("announcement-removed", "{{actor}} removed an announcement"),
        "member_removed" => by("member-removed", "{{actor}} removed {{target}} from the community"),
        "member_banned" => by("member-banned", "{{actor}} banned {{target}}"),
        "note_deleted" => by("note-deleted", "{{actor}} deleted a note about {{target}}"),
        "member_timed_out" => by("member-timed-out", "{{actor}} timed out {{target}}"),
        "ban_lifted" => by("ban-lifted", "{{actor}} lifted the ban or timeout on {{target}}"),
        "member_role_changed" if detail("role") == "MOD" => {
            by("member-made-mod", "{{actor}} made {{target}} a moderator")
        }
        "member_role_changed" => by("member-unmodded", "{{actor}} removed {{target}} as a moderator"),
        "ownership_transferred" if detail("via") == "admin" => {
            by("ownership-assigned", "A site admin gave ownership to {{target}}")
        }
        "ownership_transferred" => by("ownership-passed", "Ownership passed to {{target}}"),
        "join_request_approved" => by("request-approved", "{{actor}} approved the request of {{target}} to join"),
        "join_request_denied" => by("request-denied", "{{actor}} denied the request of {{target}} to join"),
        "invite_created" => by("invite-created", "{{actor}} created an invite link"),
        "invite_revoked" => by("invite-revoked", "{{actor}} revoked an invite link"),
        "settings_changed" => {
            let changed = e.detail.as_ref().and_then(|d| d.get("fields")).and_then(Value::as_array);
            let fields: Vec<&str> = changed
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(|field| {
                    Some(match field {
                        "verification" => t.s("field-verification", "who can post"),
                        "flairRequired" => t.s("field-flair-required", "flair required"),
                        "starThreshold" => t.s("field-star-threshold", "hall of fame threshold"),
                        "publicModLog" => t.s("field-public-log", "public moderation log"),
                        "requireImageAlt" => t.s("field-require-image-alt", "images need a description"),
                        _ => return None,
                    })
                })
                .collect();
            t.with(
                "settings-changed",
                "{{actor}} changed the community settings: {{fields}}",
                &[("actor", &actor), ("fields", &fields.join(", "))],
            )
            .into_owned()
        }
        "flair_created" => by("flair-created", "{{actor}} created the flair {{name}}"),
        "flair_updated" => by("flair-updated", "{{actor}} changed the flair {{name}}"),
        "flair_deleted" => by("flair-deleted", "{{actor}} deleted the flair {{name}}"),
        "automod_created" => by("automod-created", "{{actor}} added the AutoMod rule {{name}}"),
        "automod_updated" => by("automod-updated", "{{actor}} changed an AutoMod rule"),
        "automod_deleted" => by("automod-deleted", "{{actor}} deleted the AutoMod rule {{name}}"),
        "onboarding_changed" => by("onboarding-changed", "{{actor}} changed the onboarding questions"),
        "sisters_changed" => by("sisters-changed", "{{actor}} changed the related communities"),
        "rules_changed" => by("rules-changed", "{{actor}} changed the community rules"),
        "census_closed" => by("census-closed", "{{actor}} closed a census"),
        "challenge_cancelled" => by("challenge-cancelled", "{{actor}} cancelled a challenge"),
        "recurring_created" => use_t("recurring-threads")
            .with(
                "recurring-created",
                "{{actor}} added the recurring thread {{name}}",
                &[("actor", &actor), ("name", &named)],
            )
            .into_owned(),
        "recurring_updated" => use_t("recurring-threads")
            .with(
                "recurring-updated",
                "{{actor}} changed the recurring thread {{name}}",
                &[("actor", &actor), ("name", &named)],
            )
            .into_owned(),
        "recurring_paused" => use_t("recurring-threads")
            .with(
                "recurring-paused",
                "{{actor}} paused the recurring thread {{name}}",
                &[("actor", &actor), ("name", &named)],
            )
            .into_owned(),
        "recurring_deleted" => use_t("recurring-threads")
            .with(
                "recurring-deleted",
                "{{actor}} deleted the recurring thread {{name}}",
                &[("actor", &actor), ("name", &named)],
            )
            .into_owned(),
        "wiki_page_created" => use_t("community-wiki")
            .with(
                "modlog-page-created",
                "{{actor}} created the wiki page {{page}}",
                &[("actor", &actor), ("page", &page)],
            )
            .into_owned(),
        "wiki_page_deleted" => use_t("community-wiki")
            .with(
                "modlog-page-deleted",
                "{{actor}} deleted the wiki page {{page}}",
                &[("actor", &actor), ("page", &page)],
            )
            .into_owned(),
        "wiki_page_rolled_back" => use_t("community-wiki")
            .with(
                "modlog-page-rolled-back",
                "{{actor}} restored an earlier version of the wiki page {{page}}",
                &[("actor", &actor), ("page", &page)],
            )
            .into_owned(),
        "wiki_policy_changed" => use_t("community-wiki")
            .with(
                "modlog-policy-changed",
                "{{actor}} changed who can edit, or the pin, of the wiki page {{page}}",
                &[("actor", &actor), ("page", &page)],
            )
            .into_owned(),
        "post_pinned" => use_t("community-pins")
            .with("modlog-post-pinned", "{{actor}} pinned a post", &[("actor", &actor)])
            .into_owned(),
        "post_unpinned" => use_t("community-pins")
            .with("modlog-post-unpinned", "{{actor}} unpinned a post", &[("actor", &actor)])
            .into_owned(),
        "pins_reordered" => use_t("community-pins")
            .with("modlog-pins-reordered", "{{actor}} reordered the pinned posts", &[("actor", &actor)])
            .into_owned(),
        "event_hosted" => use_t("community-events")
            .with("modlog-event-hosted", "{{actor}} hosted an event", &[("actor", &actor)])
            .into_owned(),
        "event_cancelled" => use_t("community-events")
            .with("modlog-event-cancelled", "{{actor}} cancelled an event", &[("actor", &actor)])
            .into_owned(),
        "read_along_started" => use_t("read-alongs")
            .with("modlog-started", "{{actor}} started the read-along {{name}}", &[("actor", &actor), ("name", &named)])
            .into_owned(),
        "read_along_cancelled" => use_t("read-alongs")
            .with(
                "modlog-cancelled",
                "{{actor}} cancelled the read-along {{name}}",
                &[("actor", &actor), ("name", &named)],
            )
            .into_owned(),
        code => code.to_owned(),
    }
}
