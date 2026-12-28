use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::islands::InboxBadge;
use crate::link::Link;
use crate::viewer::use_user;

/// The phone's bar: the studio's name, search and the account.
#[component]
pub fn ShellBar() -> impl IntoView {
    let t = use_t("feed");
    view! {
        <header class="lq-bar">
            <Link to="/" class="lq-brand" {..} aria-label=t.s("shell-home-aria", "RMH Studios front page")>
                <span class="lq-mark" aria-hidden="true"></span>
                {t.s("shell-brand", "RMH Studios")}
            </Link>
            <SearchLink />
            {use_user()
                .map(|_| {
                    let label = t.s("shell-section-inbox", "Inbox");
                    // Named by its content, not `aria-label`, which would replace it: "Inbox", then "3 unread".
                    view! {
                        <Link to="/messages" class="lq-act lq-bar__inbox" {..} title=label>
                            {icon(Icon::Inbox, "")}
                            <span class="sr-only">{label}</span>
                            <InboxBadge />
                        </Link>
                    }
                })}
            <SignInLink />
        </header>
    }
}

#[component]
pub fn SearchLink() -> impl IntoView {
    let label = use_t("feed").s("shell-search", "Search");
    view! {
        <Link to="/explore" class="lq-act" {..} aria-label=label title=label>
            {icon(Icon::Search, "")}
        </Link>
    }
}

#[component]
pub fn SignInLink() -> impl IntoView {
    view! {
        <Link to="/login" class="lq-quiet lq-sm">
            {use_t("feed").s("shell-sign-in", "Sign in")}
        </Link>
    }
}
