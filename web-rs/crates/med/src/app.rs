//! Which page an address is, what every component of it can read, and the frame around it.

use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use site_ui::address::Address;

use crate::query::Cache;
use crate::shell::Frame;
#[cfg(feature = "ssr")]
use crate::views;
use crate::web;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Index,
    Live,
    School,
    Tracker,
    Lists,
    Build,
    Stats,
    Ask,
    Practice,
}

/// `:slug` last: every other page is a fixed address.
pub const ROUTES: &[(&str, Route)] = &[
    ("/med", Route::Index),
    ("/med/live", Route::Live),
    ("/med/tracker", Route::Tracker),
    ("/med/lists", Route::Lists),
    ("/med/lists/build", Route::Build),
    ("/med/stats", Route::Stats),
    ("/med/ask", Route::Ask),
    ("/med/practice", Route::Practice),
    ("/med/:slug", Route::School),
];

/// The page at `path`, and the address as it reads it.
pub fn matched(path: &str, query: Option<&str>) -> Option<(Route, Address)> {
    ROUTES.iter().find_map(|(pattern, route)| Some((*route, Address::matched(pattern, path, query)?)))
}

/// The member the page is drawn for. Their own page only: it goes in the page, which is never kept for another.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub name: Option<String>,
    pub image: Option<String>,
}

/// What a page is drawn from: the server writes it into the page and the browser mounts from it.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Seed {
    pub path: String,
    pub query: String,
    /// The answers the server had, by the address that was asked.
    pub cache: HashMap<String, String>,
    pub user: Option<User>,
    /// The year of the server's clock.
    pub year: i32,
}

/// What every component can read, by [`use_med`]. All of it is `Copy`.
#[derive(Clone, Copy)]
pub struct Med {
    pub route: Route,
    /// The address as it is now: a filter or a tab changes it in place ([`Med::set_url`]).
    pub address: RwSignal<Address>,
    pub user: StoredValue<Option<User>>,
    pub year: i32,
}

impl Med {
    pub fn signed_in(&self) -> bool {
        self.user.with_value(Option::is_some)
    }

    /// Where signing in returns to.
    pub fn login(&self) -> String {
        site_ui::address::href("/login", &[("callbackURL", Some(self.address.with(Address::whole).as_str()))])
    }

    /// `?name=` of the address, followed as it changes.
    pub fn param(&self, name: &str) -> Option<String> {
        self.address.with(|a| a.query(name).map(str::to_owned))
    }

    /// Puts `to` (a path with its query) in the address bar and lets every component read it.
    pub fn set_url(&self, to: &str, push: bool) {
        let (path, query) = to.split_once('?').unwrap_or((to, ""));
        if let Some((_, address)) = matched(path, Some(query)) {
            web::set_url(to, push);
            self.address.set(address);
        }
    }

    /// Sets (or with None takes away) parameters of this page's query.
    pub fn set_query(&self, changes: &[(&str, Option<&str>)], push: bool) {
        let address = self.address.get_untracked();
        let mut pairs: Vec<(String, String)> = address
            .pairs()
            .iter()
            .filter(|(name, _)| !changes.iter().any(|(changed, _)| changed == name))
            .cloned()
            .collect();
        pairs.extend(changes.iter().filter_map(|(n, v)| Some(((*n).to_owned(), (*v)?.to_owned()))));
        let pairs: Vec<(&str, Option<&str>)> = pairs.iter().map(|(n, v)| (n.as_str(), Some(v.as_str()))).collect();
        self.set_url(&site_ui::address::href(&address.path, &pairs), push);
    }
}

pub fn use_med() -> Med {
    expect_context::<Med>()
}

#[component]
pub fn App(
    seed: Seed,
    /// The page of a route: [`any_page`] on the server, in the browser only the one that was fetched (`browser.rs`).
    page: fn(Route) -> AnyView,
) -> impl IntoView {
    let cache = Cache(Arc::new(seed.cache.into_iter().map(|(k, v)| (k, v.into())).collect()));
    let query = (!seed.query.is_empty()).then_some(seed.query.as_str());
    let (route, address) = matched(&seed.path, query).unwrap_or((Route::Index, Address::default()));
    let med = Med { route, address: RwSignal::new(address), user: StoredValue::new(seed.user), year: seed.year };
    provide_context(med);
    provide_context(cache);
    crate::shell::provide(med);
    #[cfg(feature = "hydrate")]
    crate::browser::follow(med);
    let page = page(route);
    view! { <Frame>{page}</Frame> }
}

/// Every page. Only the server calls it: a call in the browser would put them all in one file.
#[cfg(feature = "ssr")]
pub fn any_page(route: Route) -> AnyView {
    match route {
        Route::Index => view! { <views::index::IndexPage /> }.into_any(),
        Route::Live => view! { <views::live::LivePage /> }.into_any(),
        Route::School => view! { <views::school::SchoolPage /> }.into_any(),
        Route::Tracker => view! { <views::tracker::TrackerPage /> }.into_any(),
        Route::Lists => view! { <views::lists::ListsPage /> }.into_any(),
        Route::Build => view! { <views::build::BuildPage /> }.into_any(),
        Route::Stats => view! { <views::stats::StatsPage /> }.into_any(),
        Route::Ask => view! { <views::ask::AskPage /> }.into_any(),
        Route::Practice => view! { <views::practice::PracticePage /> }.into_any(),
    }
}
