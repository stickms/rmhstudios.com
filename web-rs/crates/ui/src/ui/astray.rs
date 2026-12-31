//! The pages for when something is wrong: not found, no access, a failure. What happened, the nearest right place, and a
//! way to search. `components/errors/Astray.tsx` draws the same for the pages React draws, from the same sheet and the
//! same places.
//!
//! Nothing of the address is written out. The nearest place is one of a fixed list, chosen by the address's first part
//! alone, so it says nothing about whether anything is there.

use std::sync::LazyLock;

use leptos::prelude::*;
use serde::Deserialize;

use crate::address::Address;
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::button::{Size, Variant};

/// Sent with the page that needs it, so it asks for nothing more and no other page carries it.
const SHEET: &str = include_str!("../../sheets/astray.css");

#[derive(Deserialize)]
pub struct Place {
    at: Vec<&'static str>,
    pub to: &'static str,
    key: &'static str,
    name: &'static str,
}

static PLACES: LazyLock<Vec<Place>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../places.json")).expect("places.json: a list of places"));

/// The section an address is in, unless it is that section's own page.
pub fn near(path: &str) -> Option<&'static Place> {
    let first = path.split('/').nth(1).unwrap_or_default();
    PLACES.iter().find(|place| place.at.contains(&first) && place.to != path)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Missing,
    Closed,
    Broke,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Closed => "closed",
            Self::Broke => "broke",
        }
    }

    fn mark(self) -> &'static str {
        match self {
            Self::Missing => "404",
            Self::Closed => "403",
            Self::Broke => "500",
        }
    }
}

/// `action` is the one thing to do when the page knows better than the nearest place: where to, and its words.
pub fn astray(kind: Kind, title: &str, said: &str, action: Option<(String, String)>) -> AnyView {
    let t = use_t("c-ui");
    let path = use_context::<StoredValue<Address>>().map(|a| a.with_value(|a| a.path.clone())).unwrap_or_default();
    let place = near(&path);
    let named = place.map(|place| (place, t.s(place.key, place.name)));
    let home = t.s("astray-home", "Home");
    let first = action.or_else(|| {
        named.map(|(place, name)| {
            (localized(place.to), t.with("astray-go", "Go to {{place}}", &[("place", &name)]).into_owned())
        })
    });
    // Home is the one thing to do when there is nothing nearer.
    let home_variant = if first.is_none() { Variant::Primary } else { Variant::Default };
    let button = |variant: Variant, href: String, words: String| {
        view! {
            <a href=href data-slot="button" data-variant=variant.name() class=variant.class(Size::Default)>
                {words}
            </a>
        }
    };
    // A failure is tried again at the same address.
    view! {
        <div data-slot="site-main-column" class="astray-page" data-kind=kind.name()>
            <style inner_html=SHEET></style>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <section class="astray">
                <nav class="astray-trail" aria-label=t.s("astray-trail", "Where this is")>
                    <ol>
                        <li>
                            <a class="astray-stop" href=localized("/")>{home}</a>
                        </li>
                        {named
                            .map(|(place, name)| {
                                view! {
                                    <li>
                                        <a class="astray-stop" href=localized(place.to)>{name}</a>
                                    </li>
                                }
                            })}
                    </ol>
                </nav>
                <p class="astray-mark" aria-hidden="true">{kind.mark()}</p>
                <div class="astray-body">
                    <h1 class="astray-title">{title.to_owned()}</h1>
                    <p class="astray-said">{said.to_owned()}</p>
                    <div class="astray-ways">
                        {first.map(|(href, words)| button(Variant::Primary, href, words))}
                        {button(home_variant, localized("/"), home.to_owned())}
                    </div>
                    <form class="astray-search" role="search" action="/explore" method="get">
                        <input
                            data-slot="input"
                            class="flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted"
                            type="search"
                            name="q"
                            maxlength="200"
                            aria-label=t.s("astray-search", "Search the site")
                            placeholder=t.s("astray-search", "Search the site")
                        />
                        <button
                            type="submit"
                            data-slot="button"
                            data-variant="default"
                            class=Variant::Default.class(Size::Default)
                        >
                            {t.s("astray-search-button", "Search")}
                        </button>
                    </form>
                </div>
            </section>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_place_is_a_section_of_the_list_and_never_the_address() {
        assert_eq!(near("/games/no-such-game").map(|p| p.to), Some("/games"));
        assert_eq!(near("/u/somebody/post/1").map(|p| p.to), Some("/explore"));
        // Not the page that is wrong itself.
        assert!(near("/games").is_none());
        for path in ["/", "/nowhere", "/gamesx/1", "/<script>"] {
            assert!(near(path).is_none(), "{path}");
        }
    }

    #[test]
    fn every_place_is_a_page_and_has_its_words_in_the_catalog() {
        let catalog: std::collections::HashMap<String, serde_json::Value> =
            serde_json::from_str(include_str!("../../../../../locales/en/c-ui.json")).expect("c-ui.json");
        for place in PLACES.iter() {
            assert_eq!(catalog.get(place.key).and_then(|v| v.as_str()), Some(place.name), "{}", place.key);
        }
    }
}
