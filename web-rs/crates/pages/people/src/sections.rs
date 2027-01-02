//! /sections: every destination as a plain list (`components/shell/SectionsList.tsx`). Markup and links only, but for
//! a member's Sign out (`browser/sign_out_row.rs`).

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::PageLayout;
use crate::link::Link;
use crate::nav::{Access, PLACES, SECTIONS, Section, foot_links, is_risk_surface};
use crate::viewer::{User, use_viewer};

const ROW: &str = "sections-list__row";

/// The places the section words name.
const WORDS: [&str; 5] = ["/", "/search", "/messages", "/create", "/games"];

fn landing(section: Section, user: Option<&User>) -> (String, Icon) {
    let (href, icon) = match section {
        Section::Feed => ("/", Icon::Home),
        Section::Inbox => ("/messages", Icon::Inbox),
        Section::Explore => ("/explore", Icon::Compass),
        Section::Create => ("/create", Icon::Wand2),
        Section::Games => ("/games", Icon::Gamepad2),
        Section::You => ("/login", Icon::UserRound),
    };
    match user.filter(|_| section == Section::You) {
        Some(user) => {
            let handle = user.handle.as_deref().filter(|handle| !handle.is_empty()).unwrap_or(&user.id);
            (format!("/u/{handle}"), icon)
        }
        None => (href.to_owned(), icon),
    }
}

#[component]
pub fn SectionsPage() -> impl IntoView {
    let title = use_t("feed").s("shell-sections-title", "Sections");
    view! {
        <PageLayout title=title wide=true>
            <SectionsList />
        </PageLayout>
    }
}

/// The list itself: the page's body, and Explore's "Everything".
#[component]
pub fn SectionsList() -> impl IntoView {
    let t = use_t("feed");
    let (user, risk_hidden) = use_viewer().with_value(|viewer| (viewer.user.clone(), viewer.risk_hidden));
    let admin = user.as_ref().is_some_and(|user| user.is_admin);
    let sections = SECTIONS
        .into_iter()
        .map(|section| {
            let (href, glyph) = landing(section, user.as_ref());
            view! {
                <li>
                    <Link to=href class=ROW>
                        {icon(glyph, "")}
                        {section.word(t)}
                    </Link>
                </li>
            }
        })
        .collect_view();
    let more = PLACES
        .iter()
        .filter(|place| !WORDS.contains(&place.id))
        .filter(|place| match place.access {
            Access::Everyone => true,
            Access::Members => user.is_some(),
            Access::Admins => admin,
        })
        .filter(|place| !(risk_hidden && is_risk_surface(place.href)))
        .map(|place| {
            view! {
                <li>
                    <Link to=place.href class=ROW>
                        {icon(place.icon, "")}
                        {place.word(t)}
                    </Link>
                </li>
            }
        })
        .collect_view();
    let row = |to: &'static str, word: &'static str| {
        view! {
            <li>
                <Link to=to class=ROW>
                    {word}
                </Link>
            </li>
        }
    };
    let foot = foot_links(t).into_iter().map(|(to, word)| row(to, word)).collect_view();
    let settings = row("/settings", t.s("settings", "Settings"));
    let account = match user {
        Some(_) => view! {
            {settings}
            {row(if risk_hidden { "/wallet" } else { "/predictions" }, t.s("nav-wallet", "Wallet"))}
            <li>
                <button type="button" class=ROW>
                    {t.s("sign-out", "Sign out")}
                </button>
            </li>
        }
        .into_any(),
        None => view! { {row("/login", t.s("shell-sign-in", "Sign in"))} {settings} }.into_any(),
    };
    view! {
            <nav aria-label=t.s("shell-sections-label", "Sections")>
                <ul class="sections-list sections-list--main">{sections}</ul>
            </nav>
            <h2 class="sections-list__group">{t.s("shell-sections-more", "More places")}</h2>
            <ul class="sections-list">{more}</ul>
            <h2 class="sections-list__group">{t.s("shell-sections-foot", "More pages")}</h2>
            <ul class="sections-list">{foot}</ul>
            <h2 class="sections-list__group">{t.s("shell-sections-account", "Account")}</h2>
            <ul class="sections-list">{account}</ul>
    }
}
