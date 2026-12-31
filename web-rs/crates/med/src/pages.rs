//! The pages this crate draws, as `rmh-web` asks for them (`site_ui::Page`). One that answers None is React's.

use std::collections::HashMap;

use leptos::prelude::*;
use site_ui::address::Address;
use site_ui::i18n::Locale;
use site_ui::pages::{Answers, Drawn, Head, Kept, PAGE, Page, Year};
use site_ui::viewer::use_user;

use crate::app::{App, ROUTES, Route, Seed, User};
use crate::query::Cache;
use crate::views;

/// The route of the Vite build whose stylesheets these pages take (`scripts/web-rs/bridge.ts`).
pub const SHEETS: &str = "/med";

type Asks = fn(&Address) -> Vec<String>;
type Headed = fn(&Address, &Cache) -> Option<Head>;

macro_rules! page {
    ($path:literal, $route:ident, $module:ident, $kept:expr) => {
        Page {
            path: $path,
            route: SHEETS,
            title: "RMH Med Schools",
            kept: $kept,
            script: true,
            bare: true,
            parts: &[concat!("med_", stringify!($module))],
            asks: Some(views::$module::asks),
            member_asks: Some(views::$module::member_asks),
            draw: |address, answers| {
                let of = (views::$module::asks as Asks, views::$module::member_asks as Asks);
                draw(views::$module::READY, of, views::$module::head, address, answers)
            },
            ..PAGE
        }
    };
}

pub static PAGES: &[Page] = &[
    page!("/med", Index, index, Kept::Shortly),
    page!("/med/live", Live, live, Kept::Shortly),
    page!("/med/tracker", Tracker, tracker, Kept::No),
    page!("/med/lists", Lists, lists, Kept::No),
    page!("/med/lists/build", Build, build, Kept::No),
    page!("/med/stats", Stats, stats, Kept::No),
    page!("/med/ask", Ask, ask, Kept::No),
    page!("/med/practice", Practice, practice, Kept::No),
    page!("/med/:slug", School, school, Kept::Shortly),
];

/// The page at `path`. `rmh-web` asks this before the site's own pages.
pub fn find(path: &str, query: Option<&str>) -> Option<(&'static Page, Address)> {
    let ready = |route| match route {
        Route::Index => views::index::READY,
        Route::Live => views::live::READY,
        Route::School => views::school::READY,
        Route::Tracker => views::tracker::READY,
        Route::Lists => views::lists::READY,
        Route::Build => views::build::READY,
        Route::Stats => views::stats::READY,
        Route::Ask => views::ask::READY,
        Route::Practice => views::practice::READY,
    };
    ROUTES.iter().zip(ordered()).find_map(|((pattern, route), page)| {
        let address = Address::matched(pattern, path, query)?;
        ready(*route).then_some((page, address))
    })
}

/// [`PAGES`] in the order of [`ROUTES`].
fn ordered() -> impl Iterator<Item = &'static Page> {
    ROUTES.iter().filter_map(|(pattern, _)| PAGES.iter().find(|page| page.path == *pattern))
}

fn draw(
    ready: bool,
    (asks, member_asks): (Asks, Asks),
    head: Headed,
    address: &Address,
    answers: &Answers,
) -> Option<Drawn> {
    if !ready {
        return None;
    }
    let user = use_user();
    let mut paths = asks(address);
    if user.is_some() {
        paths.extend(member_asks(address));
    }
    let cache: HashMap<String, String> = paths
        .into_iter()
        .zip(&answers.0)
        .filter(|(_, answer)| (200..300).contains(&answer.status))
        .filter_map(|(path, answer)| Some((path, String::from_utf8(answer.body.to_vec()).ok()?)))
        .collect();
    // A public answer that failed leaves the page to React, which has its own way to fail. One that is not there is the
    // page's to say (`head`: a school's 404).
    let failed = asks(address)
        .iter()
        .zip(&answers.0)
        .any(|(_, answer)| !(200..300).contains(&answer.status) && answer.status != 404 && answer.status != 410);
    if failed {
        return None;
    }
    let missing = !asks(address).is_empty() && answers.0.first().is_some_and(|a| a.status == 404 || a.status == 410);
    let shared = Cache(std::sync::Arc::new(cache.iter().map(|(k, v)| (k.clone(), v.as_str().into())).collect()));
    let head = head(address, &shared)?;
    let query = address.whole().split_once('?').map(|(_, query)| query.to_owned()).unwrap_or_default();
    let seed = Seed {
        path: address.path.to_string(),
        query,
        cache,
        user: user.map(|u| User { id: u.id, name: u.name, image: u.image }),
        year: expect_context::<Year>().0,
    };
    // `<` would let an answer end its block.
    let block = serde_json::to_string(&seed).ok()?.replace('<', "\\u003c");
    let words = Locale::current().words_with("medschools").map(|words| words.replace('<', "\\u003c"));
    let view = view! {
        <div id="med-root">
            <App seed=seed page=crate::app::any_page />
        </div>
        {words.map(|words| view! { <script type="application/json" id="rmh-words" inner_html=words></script> })}
        <script type="application/json" id="med-data" inner_html=block></script>
        // Outside the root that is mounted anew: the site's script has its buttons.
        <site_ui::shell::cookie::CookieNotice />
    };
    Some(Drawn { view: view.into_any(), head: Some(head), status: if missing { 404 } else { 200 } })
}
