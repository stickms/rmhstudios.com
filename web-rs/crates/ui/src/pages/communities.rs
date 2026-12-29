//! The communities directory (`app/routes/_site/communities.tsx`, `CommunitiesColumn.tsx`, `LockedCommunity.tsx`):
//! its first tab. Events and spaces are React's. `browser/communities.rs` searches, starts a community and asks to
//! join one.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Badge, PageLayout};
use crate::link::localized;
use crate::ui::button::{Button, Size, Variant};
use crate::ui::{EmptyState, PageTabs, Tab};
use crate::viewer::use_user;

pub fn asks(address: &Address) -> Vec<String> {
    let q = address.query("q").map(str::trim).unwrap_or_default();
    if q.is_empty() {
        return vec!["/api/communities".to_owned()];
    }
    let query: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    vec![format!("/api/communities?q={query}")]
}

#[derive(Deserialize)]
struct Found {
    communities: Vec<Community>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    member_count: usize,
    post_count: usize,
    joined: bool,
    role: Option<String>,
    #[serde(default)]
    locked: bool,
    request_state: Option<String>,
}

pub fn communities(address: &Address, answers: &Answers) -> Option<Drawn> {
    if matches!(address.query("tab"), Some("events" | "spaces")) {
        return None;
    }
    let found: Found = answers.found(0)?;
    let searched = address.query("q").is_some_and(|q| !q.trim().is_empty());
    drawn(view(found.communities, searched))
}

const DIALOG_INPUT: &str = "surface-field w-full rounded-site-sm px-3 py-2 text-sm text-site-text placeholder:text-site-text-muted focus:border-site-accent focus:outline-none";

/// `Textarea` (`components/ui/textarea.tsx`).
const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

fn view(communities: Vec<Community>, searched: bool) -> impl IntoView {
    let site = use_t("site");
    let t = use_t("feed");
    let locked = use_t("f-communities-plus");
    let member = use_user().is_some();
    let tabs = [
        ("communities-tab-communities", "Communities", "/communities"),
        ("communities-tab-events", "Events", "/communities?tab=events"),
        ("communities-tab-spaces", "Spaces", "/communities?tab=spaces"),
    ]
    .map(|(key, english, to)| Tab {
        label: site.s(key, english).to_owned(),
        to: to.to_owned(),
        current: to == "/communities",
    });
    let search = t.s("search-communities", "Search communities");
    let new = member.then(|| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                data-act="create"
            >
                {icon(Icon::Plus, "h-4 w-4")}
                " "
                {t.s("new-button", "New")}
            </button>
        }
    });
    view! {
        <PageLayout title=site.s("communities-title", "Communities")>
            <PageTabs
                label=site.s("communities-sections", "Community sections")
                tabs=tabs.into_iter().collect()
            />
            <div
                id="communities-panel-communities"
                data-communities
                data-say-sent=locked.s("request-sent-toast", "Request sent. A moderator will review it.")
                data-say-cooldown=locked.s("request-cooldown", "You can ask again in a few days.")
                data-say-failed=locked.s("request-error", "Couldn't send your request")
                data-say-kept=locked.s("request-cancel-error", "Couldn't cancel your request")
                data-say-created=t.s("community-created", "Community created!")
                data-say-uncreated=t.s("community-create-error", "Could not create community")
                data-say-creating=t.s("creating-button", "Creating…")
            >
                <div>
                    <div class="flex items-center gap-2 pb-3" data-search-row>
                        <div class="relative min-w-0 flex-1" data-slot="search-field">
                            {icon(
                                Icon::Search,
                                "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
                            )}
                            <input
                                type="search"
                                class="h-10 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-11 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted"
                                placeholder=search
                                aria-label=search
                                value=""
                            />
                            <button
                                type="button"
                                hidden
                                class="absolute end-1 top-1/2 grid size-9 -translate-y-1/2 place-items-center rounded-site text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text pointer-coarse:size-11"
                                aria-label=use_t("c-ui").s("clear-search", "Clear search")
                            >
                                {icon(Icon::X, "h-3.5 w-3.5")}
                            </button>
                        </div>
                        {new}
                    </div>
                    {results(t, communities, searched, member)}
                </div>
                {member.then(|| (create_form(t), request_form(locked)))}
            </div>
        </PageLayout>
    }
}

fn results(t: T, communities: Vec<Community>, searched: bool, member: bool) -> AnyView {
    if communities.is_empty() {
        let (title, hint) = match searched {
            true => (
                t.s("no-communities-found", "No communities match your search."),
                t.s("no-communities-found-hint", "Try a different name, or start one of your own."),
            ),
            false => (
                t.s("no-communities-title", "No communities yet"),
                t.s("no-communities-hint", "Communities are spaces for a shared interest. Start the first one."),
            ),
        };
        if !member {
            return view! { <EmptyState title=title description=hint.to_owned() /> }.into_any();
        }
        return view! {
            <EmptyState title=title description=hint.to_owned()>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=Variant::Default.class(Size::Default)
                    data-act="create"
                >
                    {icon(Icon::Plus, "h-4 w-4")}
                    " "
                    {t.s("create-community-title", "Create a community")}
                </button>
            </EmptyState>
        }
        .into_any();
    }
    let rows = communities
        .into_iter()
        .map(|community| match community.locked {
            true => locked_card(community, member),
            false => row(t, community),
        })
        .collect_view();
    view! { <ul class="flex flex-col pb-12">{rows}</ul> }.into_any()
}

/// 1.2k, 3M.
fn short_count(n: usize) -> String {
    let of = |unit: usize, letter| {
        let tenths = format!("{:.1}", n as f64 / unit as f64);
        [tenths.strip_suffix(".0").unwrap_or(&tenths), letter].concat()
    };
    match n {
        1_000_000.. => of(1_000_000, "M"),
        1_000.. => of(1_000, "k"),
        _ => n.to_string(),
    }
}

fn row(t: T, community: Community) -> AnyView {
    let to = ["/c/", &community.slug].concat();
    let tag = match community.role.as_deref() {
        Some("ADMIN") => Some(t.s("role-owner", "Owner")),
        Some("MOD") => Some(t.s("role-mod", "Mod")),
        _ => community.joined.then(|| t.s("joined-badge", "Joined")),
    };
    let members = t
        .count("members-count", "{{formatted}} member", "{{formatted}} members", community.member_count)
        .replace("{{formatted}}", &short_count(community.member_count));
    let posts = t
        .count("posts-count", "{{formatted}} post", "{{formatted}} posts", community.post_count)
        .replace("{{formatted}}", &short_count(community.post_count));
    let media = match community.icon.filter(|icon| !icon.is_empty()) {
        Some(icon) => icon.into_any(),
        None => {
            let first: String = community.name.trim().chars().next().into_iter().flat_map(char::to_uppercase).collect();
            view! { <span aria-hidden="true">{first}</span> }.into_any()
        }
    };
    view! {
        <li class="rule-row after:start-[72px] after:end-0 after:bg-(--lq-rule)">
            <a data-slot="directory-item" class="row-hover relative flex items-start gap-4 py-5" href=localized(&to)>
                <div class="flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-[var(--lq-squircle,26%)] bg-(--lq-pool-2) text-2xl font-semibold text-site-text">
                    {media}
                </div>
                <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-2">
                        <p class="truncate text-base font-semibold text-site-text">{community.name}</p>
                        {tag
                            .map(|tag| {
                                view! {
                                    <span class="shrink-0 rounded-full bg-(--lq-pool-2) px-2 py-0.5 text-xs font-medium text-site-text-muted">
                                        {tag}
                                    </span>
                                }
                            })}
                    </div>
                    {community
                        .description
                        .filter(|text| !text.is_empty())
                        .map(|text| {
                            view! {
                                <p dir="auto" class="mt-0.5 line-clamp-2 text-sm text-site-text-muted">
                                    {text}
                                </p>
                            }
                        })}
                    <div class="t-meta mt-2 flex items-center gap-4">
                        <span class="inline-flex items-center gap-1">{icon(Icon::Users, "h-3.5 w-3.5")} {members}</span>
                        <span class="inline-flex items-center gap-1">
                            {icon(Icon::MessageSquare, "h-3.5 w-3.5")} {posts}
                        </span>
                    </div>
                </div>
            </a>
        </li>
    }
    .into_any()
}

/// A private community, to someone outside it: that it is there, and the way in.
fn locked_card(community: Community, member: bool) -> AnyView {
    let t = use_t("f-communities-plus");
    let to = ["/c/", &community.slug].concat();
    let color = community.color.filter(|c| !c.is_empty()).unwrap_or_else(|| "var(--site-accent)".to_owned());
    let tile = community.icon.filter(|icon| !icon.is_empty()).unwrap_or_else(|| "👥".to_owned());
    let members = t.count("locked-members", "{{count}} member", "{{count}} members", community.member_count);
    let join = match member {
        true => join(t, community.slug, community.request_state.as_deref()),
        false => {
            let back = ["/login?callbackURL=%2Fc%2F", &community.slug].concat();
            view! {
                <a
                    data-slot="button"
                    data-variant="primary"
                    data-size="sm"
                    class=Variant::Primary.class(Size::Sm).replace("justify-center", "justify-end")
                    href=localized(&back)
                >
                    {t.s("request-signin", "Sign in to request to join")}
                </a>
            }
            .into_any()
        }
    };
    view! {
        <li class="rule-row py-3">
            <div class="flex flex-col gap-3 relative">
                <a class="row-hover block" href=localized(&to)>
                    <div class="flex items-start gap-4">
                        <div
                            class="flex h-14 w-14 shrink-0 items-center justify-center rounded-site text-3xl"
                            style=format!("background:{color}22")
                            aria-hidden="true"
                        >
                            {tile}
                        </div>
                        <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-center gap-2">
                                <h2 class="truncate text-base font-semibold text-site-text">{community.name}</h2>
                                <Badge>{icon(Icon::Lock, "")} {t.s("locked-badge", "Private")}</Badge>
                            </div>
                            {community
                                .description
                                .filter(|text| !text.is_empty())
                                .map(|text| {
                                    view! {
                                        <p dir="auto" class="mt-0.5 line-clamp-3 text-sm text-site-text-muted">
                                            {text}
                                        </p>
                                    }
                                })}
                            <p class="mt-2 inline-flex items-center gap-1 text-xs text-site-text-muted">
                                {icon(Icon::Users, "h-3.5 w-3.5")}
                                {members.into_owned()}
                            </p>
                        </div>
                    </div>
                </a>
                {join}
            </div>
        </li>
    }
    .into_any()
}

/// Both of a member's states with a locked community: asking, and waiting. `state` says which is shown.
fn join(t: T, slug: String, state: Option<&str>) -> AnyView {
    let pending = state == Some("PENDING");
    view! {
        <div data-join=slug>
            <div class="flex flex-wrap items-center gap-2 justify-end" role="status" data-pending hidden=!pending>
                <span class="text-sm font-medium text-site-text-muted">{t.s("request-pending", "Request sent")}</span>
                <Button variant=Variant::Ghost size=Size::Sm act="withdraw" label=t.s("request-cancel", "Cancel request") />
            </div>
            <div class="flex flex-wrap items-center gap-2 justify-end" data-ask hidden=pending>
                {(state == Some("DENIED"))
                    .then(|| {
                        view! {
                            <span class="text-xs text-site-text-muted">
                                {t.s("request-denied", "Your last request wasn't approved.")}
                            </span>
                        }
                    })}
                <button
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded="false"
                    data-slot="button"
                    data-variant="primary"
                    data-size="sm"
                    class=Variant::Primary.class(Size::Sm)
                    data-act="ask"
                >
                    <span data-slot="button-label" class="contents">
                        {t.s("request-button", "Request to join")}
                    </span>
                </button>
            </div>
        </div>
    }
    .into_any()
}

/// The create dialog's body, for the browser to open.
fn create_form(t: T) -> impl IntoView {
    view! {
        <template data-create>
            <div class="flex flex-col gap-2 pr-11 text-left">
                <h2 data-slot="dialog-title" class="t-heading">
                    {t.s("create-community-title", "Create a community")}
                </h2>
            </div>
            <input
                name="name"
                aria-label=t.s("field-community-name", "Community name")
                class=DIALOG_INPUT
                placeholder=t.s("name-placeholder", "Name")
                maxlength="60"
                value=""
            />
            <textarea
                name="description"
                aria-label=t.s("field-community-description", "Community description")
                class=DIALOG_INPUT
                placeholder=t.s("description-placeholder", "Description (optional)")
                rows="2"
                maxlength="500"
            ></textarea>
            <input
                name="icon"
                aria-label=t.s("field-community-icon", "Community emoji icon")
                class=DIALOG_INPUT
                placeholder=t.s("icon-placeholder", "Emoji icon (optional, e.g. 🎮)")
                maxlength="8"
                value=""
            />
            <div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4">
                <Button variant=Variant::Ghost act="dismiss" label=t.s("cancel-button", "Cancel") />
                <Button act="send" label=t.s("create-button", "Create") />
            </div>
        </template>
    }
}

fn request_form(t: T) -> impl IntoView {
    view! {
        <template data-request>
            <div class="flex flex-col gap-2 pr-11 text-left">
                <h2 data-slot="dialog-title" class="t-heading">
                    {t.s("request-title", "Request to join")}
                </h2>
                <p data-dialog-description class="text-sm text-site-text-muted">
                    {t.s("request-description", "The owner or a moderator will review your request.")}
                </p>
            </div>
            <div class="flex flex-col gap-2">
                <label class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text peer-disabled:cursor-not-allowed peer-disabled:opacity-70" for="join-message">
                    {t.s("request-message-label", "Message (optional)")}
                </label>
                <textarea
                    id="join-message"
                    class=TEXTAREA
                    maxlength="280"
                    rows="3"
                    placeholder=t.s("request-message-placeholder", "Say why you would like to join")
                ></textarea>
            </div>
            <div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4">
                <Button variant=Variant::Ghost act="dismiss" label=t.s("request-dialog-cancel", "Cancel") />
                <Button act="send" label=t.s("request-send", "Send request") />
            </div>
        </template>
    }
}

#[cfg(test)]
mod tests {
    use super::short_count;

    #[test]
    fn large_counts_are_shortened() {
        let words = [999, 1000, 1250, 3_000_000].map(short_count);
        assert_eq!(words, ["999", "1k", "1.2k", "3M"]);
    }
}
