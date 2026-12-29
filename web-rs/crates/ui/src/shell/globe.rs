//! The planet the site is navigated by, as plain markup (`components/shell/GlobeNav.tsx`, `GlobeBar.tsx`;
//! docs/design/navigation.md): the still body, a phone's chain of places, the moon that opens it all, every place as a
//! link in orbit, and the account's bar. `lib/planet` moves it, on pages that load no other script too, and owns every
//! attribute it writes. Where no script runs at all the moon is a link to the page of sections.

use leptos::prelude::*;

use crate::avatar::UserAvatar;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::{Link, current_path, is_within, link_state, localized};
use crate::nav::{Access, PLACES, Place, SECTIONS, Section, TOOLBOX, place_by_id};
use crate::viewer::{User, use_viewer};

/// The places in a phone's chain, two each side of the moon.
const CHAIN: [&str; 4] = ["/", "/search", "/create", "/games"];

/// The places this reader's planet carries. A self-excluded member gets no coin games (W8); the Toolbox comes after
/// Developer for one who pinned it.
fn pins(user: Option<&User>, risk_hidden: bool, toolbox: bool) -> Vec<&'static Place> {
    let admin = user.is_some_and(|u| u.is_admin);
    let mut places: Vec<&'static Place> = PLACES
        .iter()
        .filter(|p| match p.access {
            Access::Everyone => true,
            Access::Members => user.is_some(),
            Access::Admins => admin,
        })
        .filter(|p| !(risk_hidden && (is_within(p.href, "/predictions") || is_within(p.href, "/wager"))))
        .collect();
    if toolbox {
        let after = places.iter().position(|p| p.id == "/developer").map_or(places.len(), |i| i + 1);
        places.insert(after, &TOOLBOX);
    }
    places
}

/// Where a section lands. "You" is the reader's own page.
fn section_href(section: Section, user: Option<&User>) -> String {
    match section {
        Section::Feed => localized("/"),
        Section::Inbox => localized("/messages"),
        Section::Explore => localized("/explore"),
        Section::Create => localized("/create"),
        Section::Games => localized("/games"),
        Section::You => user.map_or_else(|| localized("/login"), profile_href),
    }
}

fn profile_href(user: &User) -> String {
    let name = user.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&user.id);
    format!("/u/{name}")
}

#[component]
pub fn GlobeNav() -> impl IntoView {
    let t = use_t("feed");
    let path = &*current_path();
    let (user, risk_hidden, toolbox) = use_viewer().with_value(|v| {
        let toolbox = v.layout.as_ref().is_some_and(|l| l.sidebar.pinned.iter().any(|id| id == TOOLBOX.id));
        (v.user.clone(), v.risk_hidden, toolbox)
    });
    let member = user.is_some();
    let section = Section::of(path);
    let open = t.s("shell-globe-open", "Open navigation");
    let sections = t.s("shell-sections-label", "Sections");
    // The sections either side of this page's, which a swipe on the moon steps to.
    let ring = SECTIONS.iter().copied().filter(|s| member || *s != Section::You).collect::<Vec<_>>();
    let here = ring.iter().position(|s| Some(*s) == section);
    let previous = here.and_then(|i| i.checked_sub(1)).map(|i| ring[i]);
    let next = ring.get(here.map_or(0, |i| i + 1)).copied();
    let to = |s: Section| section_href(s, user.as_ref());
    view! {
        <div class="globe-nav" data-floating="hub">
            <div class="globe-nav__veil" aria-hidden="true"></div>
            <div class="globe-nav__sky" aria-hidden="true">
                <div class="globe-nav__planet"></div>
            </div>
            <nav class="globe-nav__tabs" aria-label=sections>
                {CHAIN
                    .iter()
                    .filter_map(|id| place_by_id(id))
                    .map(|place| {
                        let own = Section::of(place.href);
                        let (class, status) = link_state(place.href, "globe-nav__tab");
                        view! {
                            <a
                                class=class
                                data-status=status
                                data-place=place.id
                                aria-current=(own == section).then_some("page")
                                href=localized(place.href)
                            >
                                {icon(place.icon, "")}
                                <span>{own.map(|s| s.word(t))}</span>
                            </a>
                        }
                    })
                    .collect_view()}
            </nav>
            <div class="globe-nav__dock">
                <button
                    type="button"
                    class="globe-nav__globe"
                    data-globe-button=""
                    data-close=t.s("shell-globe-close", "Close navigation")
                    aria-expanded="false"
                    aria-controls="globe-pins"
                    aria-label=open
                ></button>
                <span class="globe-nav__peek" aria-hidden="true">
                    {previous
                        .map(|s| {
                            view! {
                                <a data-side="prev" tabindex="-1" href=to(s)>
                                    {icon(Icon::ChevronLeft, "")}
                                    {s.word(t)}
                                </a>
                            }
                        })}
                    {next
                        .map(|s| {
                            view! {
                                <a data-side="next" tabindex="-1" href=to(s)>
                                    {s.word(t)}
                                    {icon(Icon::ChevronRight, "")}
                                </a>
                            }
                        })}
                </span>
                <a class="globe-nav__fallback" href="/sections">
                    {open}
                </a>
            </div>
            <nav id="globe-pins" class="globe-nav__pins" inert="" aria-label=sections>
                {pins(user.as_ref(), risk_hidden, toolbox)
                    .into_iter()
                    .map(|place| {
                        let (class, status) = link_state(place.href, "globe-nav__pin");
                        view! {
                            <a
                                class=class
                                data-status=status
                                data-place=place.id
                                draggable="false"
                                aria-current=place.is_current(path).then_some("page")
                                href=localized(place.href)
                            >
                                <span class="globe-nav__pin-dot">{icon(place.icon, "")}</span>
                                <span class="globe-nav__pin-name">{place.globe_word(t)}</span>
                            </a>
                        }
                    })
                    .collect_view()}
            </nav>
            <div class="globe-nav__word" aria-hidden="true"></div>
            <GlobeBar />
        </div>
    }
}

/// The account's row, while the planet is out.
#[component]
fn GlobeBar() -> impl IntoView {
    let t = use_t("feed");
    let user = use_viewer().with_value(|v| v.user.clone());
    let (sign_in, search, settings) =
        (t.s("shell-sign-in", "Sign in"), t.s("search", "Search"), t.s("settings", "Settings"));
    let account = match &user {
        Some(user) => {
            let profile = t.s("profile", "Profile");
            let name =
                user.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| t.s("shell-you-fallback", "You").into());
            let label = t.with("shell-your-profile", "Your profile, {{name}}", &[("name", &name)]).into_owned();
            let image = user.image.clone().filter(|i| !i.is_empty());
            let href = profile_href(user);
            let here = is_within(&current_path(), &href);
            view! {
                <a
                    class=if here { "globe-nav__bar-item active" } else { "globe-nav__bar-item" }
                    data-globe-stop=""
                    aria-label=label
                    title=profile
                    href=href
                    data-status=here.then_some("active")
                    aria-current=here.then_some("page")
                >
                    <UserAvatar src=image size=22 fallback_name=name.clone() />
                    <span class="globe-nav__bar-label">{profile}</span>
                </a>
            }
            .into_any()
        }
        None => view! {
            <Link to="/login" class="globe-nav__bar-item" {..} data-globe-stop="" title=sign_in>
                {icon(Icon::LogIn, "")}
                <span class="globe-nav__bar-label">{sign_in}</span>
            </Link>
        }
        .into_any(),
    };
    let sign_out = user.is_some().then(|| {
        let words = t.s("sign-out", "Sign out");
        view! {
            <button type="button" class="globe-nav__bar-item" data-globe-stop="" data-sign-out="" title=words>
                {icon(Icon::LogOut, "")}
                <span class="globe-nav__bar-label">{words}</span>
            </button>
        }
    });
    view! {
        <div class="globe-nav__bar" role="group" aria-label=t.s("shell-account-menu-label", "Account") inert="">
            {account}
            // The command palette where script runs (`browser::globe`), else the page that searches.
            <Link to="/explore" class="globe-nav__bar-item" {..} data-globe-stop="" data-palette="" title=search>
                {icon(Icon::Search, "")}
                <span class="globe-nav__bar-label">{search}</span>
            </Link>
            <Link to="/settings" class="globe-nav__bar-item" {..} data-globe-stop="" title=settings>
                {icon(Icon::Settings, "")}
                <span class="globe-nav__bar-label">{settings}</span>
            </Link>
            {sign_out}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_is_carried_to_the_places_they_may_see() {
        let ids = |user: Option<&User>, hidden| pins(user, hidden, false).iter().map(|p| p.id).collect::<Vec<_>>();
        let member = User { id: "u1".into(), ..User::default() };
        let admin = User { is_admin: true, ..member.clone() };
        assert!(!ids(None, false).contains(&"/messages") && ids(None, false).len() == 12);
        assert!(ids(Some(&member), false).contains(&"/messages") && !ids(Some(&member), false).contains(&"/admin"));
        assert!(ids(Some(&admin), false).len() == 14);
        assert!(!ids(Some(&member), true).contains(&"/predictions"));
        assert_eq!(pins(None, false, true)[10].id, "/tools");
        assert_eq!(profile_href(&User { handle: Some("ada".into()), ..member }), "/u/ada");
    }
}
