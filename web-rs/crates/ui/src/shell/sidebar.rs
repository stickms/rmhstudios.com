use leptos::prelude::*;

use super::bar::{Account, SearchLink};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::islands::{InboxBadge, StemMore};
use crate::link::{Link, current_path, link_state, localized};
use crate::nav::{Group, Place, Section, stem_groups};
use crate::viewer::{scripted, use_viewer};

/// The desktop's column of places, in groups, with the room the globe sits in at its foot.
#[component]
pub fn Sidebar() -> impl IntoView {
    let t = use_t("feed");
    let mut groups = use_viewer().with_value(|viewer| {
        let none = Default::default();
        stem_groups(
            viewer.layout.as_ref().map_or(&none, |layout| &layout.sidebar),
            viewer.user.is_some(),
            viewer.user.as_ref().is_some_and(|user| user.is_admin),
            viewer.risk_hidden,
        )
    });
    let member = use_viewer().with_value(|viewer| viewer.user.is_some());
    let lead = (!groups.is_empty()).then(|| groups.remove(0));
    let (others, alone) = (!groups.is_empty(), groups.is_empty());
    // A group's head is a row of its own, so its hairline stays while any of its places do.
    let rows = move |group: Group, broken: bool| {
        let head = (broken || !group.name.is_empty()).then(|| {
            let named = (!group.name.is_empty()).then_some(group.name);
            let unnamed = named.is_none().then_some("true");
            view! {
                <li class="site-sidebar__group" data-break=broken.then_some("") aria-hidden=unnamed>
                    {named
                        .map(|name| {
                            view! {
                                <span class="site-sidebar__group-name" dir="auto">
                                    {name}
                                </span>
                            }
                        })}
                </li>
            }
        });
        let places = group.places.into_iter().map(|place| view! { <PlaceRow place=place member=member /> });
        (head, places.collect_view())
    };
    view! {
        <aside class="site-sidebar">
            <div class="site-sidebar__inner">
                <div class="site-sidebar__surface" aria-hidden="true"></div>
                <div class="site-sidebar__brand">
                    <Link to="/" class="lq-brand" {..} aria-label=t.s("shell-home-aria", "RMH Studios front page")>
                        <span class="lq-mark" aria-hidden="true"></span>
                        <span class="site-sidebar__brand-name">{t.s("shell-brand", "RMH Studios")}</span>
                    </Link>
                    <div class="site-sidebar__tools">
                        <SearchLink />
                        <Account />
                    </div>
                </div>
                {lead
                    .map(|group| {
                        view! {
                            <nav class="site-sidebar__sections" aria-label=t.s("shell-sections-label", "Sections")>
                                <ul class="site-sidebar__list">
                                    {rows(group, false)} {alone.then(|| view! { <MorePlaces /> })}
                                </ul>
                            </nav>
                        }
                    })}
                {others
                    .then(|| {
                        view! {
                            <nav class="site-sidebar__more" aria-label=t.s("shell-sections-more", "More places")>
                                <ul class="site-sidebar__list">
                                    {groups.into_iter().map(|group| rows(group, true)).collect_view()} <MorePlaces />
                                </ul>
                            </nav>
                        }
                    })}
                <div class="site-sidebar__globe-space" aria-hidden="true"></div>
            </div>
        </aside>
    }
}

/// A place: lit on its own pages, or, for one of the four words at the top, on its whole section's.
#[component]
fn PlaceRow(place: &'static Place, member: bool) -> impl IntoView {
    let t = use_t("feed");
    let path = &*current_path();
    let current = match place.section() {
        Some(section) => Section::of(path) == Some(section),
        None => place.is_current(path),
    };
    let (class, status) = link_state(place.href, "site-sidebar__link");
    let toolbox = place.href == "/tools" && (path == "/tools" || path.starts_with("/tools/"));
    view! {
        <li data-place=place.id>
            <a class=class data-status=status href=localized(place.href) aria-current=current.then_some("page")>
                {icon(place.icon, "")}
                <span class="site-sidebar__label">{place.sidebar_word(t)}</span>
                {(member && place.id == "/messages").then(|| view! { <InboxBadge class="site-sidebar__count".to_owned() /> })}
            </a>
            {toolbox.then(crate::pages::tools::sidebar_pins)}
        </li>
    }
}

/// The row that lists what a short window has no room for. With script it has its menu; without, it only holds its
/// (hidden) place.
#[component]
fn MorePlaces() -> impl IntoView {
    view! {
        <li class="site-sidebar__overflow" data-yield="" inert="">
            <button
                data-slot="button"
                data-variant="ghost"
                data-size="icon"
                class="relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger text-site-text hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 site-sidebar__link"
                type="button"
                aria-haspopup="menu"
                aria-expanded="false"
            >
                {icon(Icon::Ellipsis, "")}
                <span class="site-sidebar__label">{use_t("feed").s("shell-more-places", "More")}</span>
            </button>
            {scripted().then(|| view! { <StemMore /> })}
        </li>
    }
}
