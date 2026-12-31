//! The communities directory (`app/routes/_site/communities.tsx`, `CommunitiesColumn.tsx`, `LockedCommunity.tsx`)
//! and its tabs; events and spaces are drawn by `communities_tabs.rs`. `browser/communities.rs` searches, starts a
//! community and asks to join one.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, communities_tabs, drawn};
use crate::address::Address;
use crate::calc::patch;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Button, Size, Variant};
use crate::ui::{EmptyState, PageTabs, Tab};
use crate::viewer::use_user;

/// `?tab=`.
fn tab(address: &Address) -> &'static str {
    match address.query("tab") {
        Some("events") => "events",
        Some("spaces") => "spaces",
        _ => "communities",
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    let tab = tab(address);
    if tab != "communities" {
        return communities_tabs::asks(tab, address);
    }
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
    match tab(address) {
        "events" => return drawn(page("events", communities_tabs::events(address, answers)?)),
        "spaces" => return drawn(page("spaces", communities_tabs::spaces(answers)?)),
        _ => {}
    }
    let found = if early() { Found { communities: Vec::new() } } else { answers.found(0)? };
    let searched = address.query("q").is_some_and(|q| !q.trim().is_empty());
    drawn(page("communities", view(found.communities, searched).into_any()))
}

/// The page around a tab's panel: the title and the three tabs.
fn page(current: &'static str, panel: AnyView) -> impl IntoView {
    let site = use_t("site");
    let tabs = [
        ("communities-tab-communities", "Communities", "communities"),
        ("communities-tab-events", "Events", "events"),
        ("communities-tab-spaces", "Spaces", "spaces"),
    ]
    .map(|(key, english, id)| Tab {
        label: site.s(key, english).to_owned(),
        to: match id {
            "communities" => "/communities".to_owned(),
            _ => ["/communities?tab=", id].concat(),
        },
        current: id == current,
    });
    view! {
        <div data-slot="site-main-column" class="cm-page w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="cm-head">
                <h1 class="cm-title" style=crate::layout::poster(site.s("communities-title", "Communities"))>{site.s("communities-title", "Communities")}</h1>
                <PageTabs
                    label=site.s("communities-sections", "Community sections")
                    tabs=tabs.into_iter().collect()
                />
            </header>
            {panel}
        </div>
    }
}

const DIALOG_INPUT: &str = "surface-field w-full rounded-site-sm px-3 py-2 text-sm text-site-text placeholder:text-site-text-muted focus:border-site-accent focus:outline-none";

/// `Textarea` (`components/ui/textarea.tsx`).
const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

fn view(communities: Vec<Community>, searched: bool) -> impl IntoView {
    let t = use_t("feed");
    let locked = use_t("f-communities-plus");
    let member = use_user().is_some();
    let search = t.s("search-communities", "Search communities");
    let new = member.then(|| {
        view! {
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
                {t.s("new-button", "New")}
            </button>
        }
    });
    view! {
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
                data-say-unjoined=t.s("could-not-update-membership", "Could not update membership")
            >
                <div>
                    <div class="cm-bar" data-search-row>
                        <div class="relative min-w-0 flex-1" data-slot="search-field">
                            {icon(
                                Icon::Search,
                                "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
                            )}
                            <input
                                type="search"
                                class="h-11 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-11 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted"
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
    }
}

fn results(t: T, communities: Vec<Community>, searched: bool, member: bool) -> AnyView {
    if early() {
        return view! { <Waiting count=8 class="cm-wall" height="19rem" /> }.into_any();
    }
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
            return view! { <div class="cm-none"><EmptyState title=title description=hint.to_owned() /></div> }
                .into_any();
        }
        return view! {
            <div class="cm-none">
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
            </div>
        }
        .into_any();
    }
    let rows = communities.into_iter().map(|community| tile(t, community, member)).collect_view();
    view! { <ul class="cm-wall">{rows}</ul> }.into_any()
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

fn members_of(t: T, n: usize) -> String {
    t.count("members-count", "{{formatted}} member", "{{formatted}} members", n)
        .replace("{{formatted}}", &short_count(n))
}

/// One community on the wall: its patch, its name, and the way in.
fn tile(t: T, community: Community, member: bool) -> impl IntoView {
    let plus = use_t("f-communities-plus");
    let to = ["/c/", &community.slug].concat();
    let style = patch::colour(community.color.as_deref(), &community.name);
    let art = patch::svg(&community.name);
    let mark = community
        .icon
        .filter(|icon| !icon.is_empty())
        .unwrap_or_else(|| community.name.trim().chars().next().into_iter().flat_map(char::to_uppercase).collect());
    let locked = community.locked;
    let tag = match community.role.as_deref() {
        Some("ADMIN") => Some(t.s("role-owner", "Owner")),
        Some("MOD") => Some(t.s("role-mod", "Mod")),
        _ => community.joined.then(|| t.s("joined-badge", "Joined")),
    };
    let posts = (!locked).then(|| {
        let n = t
            .count("posts-count", "{{formatted}} post", "{{formatted}} posts", community.post_count)
            .replace("{{formatted}}", &short_count(community.post_count));
        view! { <span>{icon(Icon::MessageSquare, "h-3.5 w-3.5")} {n}</span> }
    });
    let count = members_of(t, community.member_count);
    let after = (member && !locked && !community.joined).then(|| members_of(t, community.member_count + 1));
    let way_in = if locked {
        match member {
            true => join(plus, community.slug.clone(), community.request_state.as_deref()),
            false => {
                let back = ["/login?callbackURL=%2Fc%2F", &community.slug].concat();
                view! {
                    <a
                        data-slot="button"
                        data-variant="default"
                        data-size="sm"
                        class=Variant::Default.class(Size::Sm)
                        href=localized(&back)
                    >
                        {plus.s("request-signin", "Sign in to request to join")}
                    </a>
                }
                .into_any()
            }
        }
    } else if community.joined {
        ().into_any()
    } else if member {
        let slug = community.slug.clone();
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                data-act="join"
                data-slug=slug
            >
                {icon(Icon::Plus, "h-4 w-4")}
                " "
                {t.s("join", "Join")}
                <span class="cm-sr">" " {community.name.clone()}</span>
            </button>
        }
        .into_any()
    } else {
        let back = ["/login?callbackURL=%2Fc%2F", &community.slug].concat();
        view! {
            <a
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                href=localized(&back)
            >
                {t.s("join", "Join")}
                <span class="cm-sr">" " {community.name.clone()}</span>
            </a>
        }
        .into_any()
    };
    view! {
        <li
            class="cm-patch"
            style=style
            data-joined=community.joined.then_some("")
            data-locked=locked.then_some("")
        >
            <a class="cm-face" href=localized(&to) tabindex="-1" aria-hidden="true">
                <span class="cm-art" inner_html=art></span>
                <span class="cm-eye">{mark}</span>
            </a>
            <div class="cm-label">
                <h2 class="cm-name">
                    <a data-slot="directory-item" href=localized(&to) dir="auto">{community.name}</a>
                </h2>
                {community
                    .description
                    .filter(|text| !text.is_empty())
                    .map(|text| view! { <p class="cm-about" dir="auto">{text}</p> })}
                <p class="cm-meta">
                    {locked
                        .then(|| {
                            view! {
                                <span>{icon(Icon::Lock, "h-3.5 w-3.5")} {plus.s("locked-badge", "Private")}</span>
                            }
                        })}
                    <span data-count>{icon(Icon::Users, "h-3.5 w-3.5")} {count}</span>
                    {after
                        .map(|after| {
                            view! {
                                <span data-count-after hidden="">{icon(Icon::Users, "h-3.5 w-3.5")} {after}</span>
                            }
                        })}
                    {posts}
                </p>
                <div class="cm-act">
                    {way_in}
                    {(!locked)
                        .then(|| {
                            view! {
                                <span class="cm-tag" data-tag hidden=tag.is_none()>
                                    {icon(Icon::Check, "h-3.5 w-3.5")}
                                    {tag.unwrap_or_else(|| t.s("joined-badge", "Joined"))}
                                </span>
                            }
                        })}
                </div>
            </div>
        </li>
    }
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

pub(super) fn request_form(t: T) -> impl IntoView {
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
