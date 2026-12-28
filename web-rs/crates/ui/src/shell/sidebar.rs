use leptos::prelude::*;

use super::bar::{SearchLink, SignInLink};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::{Link, current_path, link_state, localized};
use crate::nav::{Place, SIDEBAR_GROUPS, Section, place_by_id};

/// The desktop's column of places, in groups, with the room the globe sits in at its foot.
#[component]
pub fn Sidebar() -> impl IntoView {
    let t = use_t("feed");
    let [lead, others @ ..] = SIDEBAR_GROUPS;
    let rows = |ids: &'static [&'static str]| {
        ids.iter().filter_map(|id| place_by_id(id)).map(|place| view! { <PlaceRow place=place /> }).collect_view()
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
                        <SignInLink />
                    </div>
                </div>
                <nav class="site-sidebar__sections" aria-label=t.s("shell-sections-label", "Sections")>
                    <ul class="site-sidebar__list">{rows(lead)}</ul>
                </nav>
                <nav class="site-sidebar__more" aria-label=t.s("shell-sections-more", "More places")>
                    <ul class="site-sidebar__list">
                        {others
                            .map(|ids| {
                                view! {
                                    <li class="site-sidebar__group" data-break="" aria-hidden="true"></li>
                                    {rows(ids)}
                                }
                            })
                            .collect_view()} <MorePlaces />
                    </ul>
                </nav>
                <div class="site-sidebar__globe-space" aria-hidden="true"></div>
            </div>
        </aside>
    }
}

/// A place: lit on its own pages, or, for one of the four words at the top, on its whole section's.
#[component]
fn PlaceRow(place: &'static Place) -> impl IntoView {
    let t = use_t("feed");
    let path = current_path();
    let current = match place.section() {
        Some(section) => Section::of(path) == Some(section),
        None => place.is_current(path),
    };
    let (class, status) = link_state(place.href, "site-sidebar__link");
    view! {
        <li data-place=place.id>
            <a class=class data-status=status href=localized(place.href) aria-current=current.then_some("page")>
                {icon(place.icon, "")}
                <span class="site-sidebar__label">{place.sidebar_word(t)}</span>
            </a>
        </li>
    }
}

/// The row that lists what a short window has no room for. Script fills it, so here it only holds its (hidden) place.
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
        </li>
    }
}
