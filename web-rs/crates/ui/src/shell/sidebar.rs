use leptos::prelude::*;

use super::bar::{Account, SearchLink};
use super::lay::{Item, Stand, lay};
use crate::i18n::use_t;
use crate::islands::InboxBadge;
use crate::link::{Link, current_path, link_state, localized};
use crate::nav::{Group, Place, Section, stem_groups};
use crate::viewer::use_viewer;

/// The desktop's places, in groups, their names on the curve of the globe (docs/design/navigation.md).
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
    let path = &*current_path();
    let mut items = Vec::new();
    let mut here = None;
    let mut places = 0;
    for (i, group) in groups.iter().enumerate() {
        if i > 0 || !group.name.is_empty() {
            items.push(Item::head(&group.name));
        }
        for place in &group.places {
            if here.is_none() && is_here(place, path) {
                here = Some(places);
            }
            places += 1;
            items.push(Item::place(place.sidebar_word(t)));
        }
    }
    let mut stands = lay(&items, here, false).into_iter();
    let mut next = move || stands.next().unwrap_or_default();
    let lead = (!groups.is_empty()).then(|| groups.remove(0));
    // A group's head is a row of its own, so its room stays while any of its places do.
    let mut rows = move |group: Group, broken: bool| {
        let head = (broken || !group.name.is_empty()).then(|| {
            let named = (!group.name.is_empty()).then_some(group.name);
            let unnamed = named.is_none().then_some("true");
            view! {
                <li
                    class="site-sidebar__group"
                    style=next().style()
                    data-break=broken.then_some("")
                    aria-hidden=unnamed
                >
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
        let places: Vec<_> = group
            .places
            .into_iter()
            .map(|place| view! { <PlaceRow place=place member=member stand=next() /> })
            .collect();
        (head, places)
    };
    view! {
        <aside class="site-sidebar">
            <div class="site-sidebar__inner">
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
                                <ul class="site-sidebar__list">{rows(group, false)}</ul>
                            </nav>
                        }
                    })}
                {(!groups.is_empty())
                    .then(|| {
                        view! {
                            <nav class="site-sidebar__more" aria-label=t.s("shell-sections-more", "More places")>
                                <ul class="site-sidebar__list">
                                    {groups.into_iter().map(|group| rows(group, true)).collect_view()}
                                </ul>
                            </nav>
                        }
                    })}
            </div>
        </aside>
    }
}

/// A place is lit on its own pages, or, for one of the four words at the top, on its whole section's.
fn is_here(place: &Place, path: &str) -> bool {
    match place.section() {
        Some(section) => Section::of(path) == Some(section),
        None => place.is_current(path),
    }
}

#[component]
fn PlaceRow(place: &'static Place, member: bool, stand: Stand) -> impl IntoView {
    let t = use_t("feed");
    let current = is_here(place, &current_path());
    let (class, status) = link_state(place.href, "site-sidebar__link");
    view! {
        <li data-place=place.id style=stand.style()>
            <a class=class data-status=status href=localized(place.href) aria-current=current.then_some("page")>
                <span class="site-sidebar__label">{place.sidebar_word(t)}</span>
                {(member && place.id == "/messages").then(|| view! { <InboxBadge class="site-sidebar__count".to_owned() /> })}
            </a>
        </li>
    }
}
