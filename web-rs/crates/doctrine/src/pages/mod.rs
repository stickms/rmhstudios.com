//! /strategies (`app/routes/strategies*`, `features/doctrine/ui`), drawn from `/api/doctrine/*`. Its behaviour is
//! `browser/`. No page of it listens to the realtime hub: React's ask the API, and so do these.

use site_ui::Page;
use site_ui::pages::PAGE;

mod calc;
mod feed;
mod play;
mod profile;
mod puzzles;
mod safehouse;
mod shell;

const BASE: Page = Page {
    route: "/strategies",
    sheet: Some(include_str!("../../doctrine.css")),
    script: true,
    bare: true,
    parts: &["doctrine"],
    asks: Some(shell::status_ask),
    ..PAGE
};

// A named address comes before the one with `:mode` in the same place.
pub static PAGES: &[&[Page]] = &[LIST];

static LIST: &[Page] = &[
    Page {
        path: "/strategies",
        draw: feed::dashboard,
        member_asks: Some(shell::reputation_ask),
        asks: Some(feed::dashboard_asks),
        ..BASE
    },
    Page { path: "/strategies/incidents", draw: feed::incidents, asks: Some(feed::incidents_asks), ..BASE },
    Page { path: "/strategies/sahur", draw: feed::sahur, ..BASE },
    Page {
        path: "/strategies/puzzles",
        draw: puzzles::index,
        member_asks: Some(shell::reputation_ask),
        asks: Some(puzzles::index_asks),
        ..BASE
    },
    Page { path: "/strategies/puzzles/archive", draw: puzzles::archive, ..BASE },
    Page {
        path: "/strategies/puzzles/leaderboard",
        draw: puzzles::leaderboard,
        asks: Some(puzzles::leaderboard_asks),
        ..BASE
    },
    Page {
        path: "/strategies/puzzles/:mode",
        draw: play::page,
        asks: Some(play::asks),
        member_asks: Some(play::member_asks),
        ..BASE
    },
    Page { path: "/strategies/safehouse", draw: safehouse::feed, member_asks: Some(safehouse::feed_ask), ..BASE },
    Page {
        path: "/strategies/safehouse/drops",
        draw: safehouse::drops,
        member_asks: Some(safehouse::drops_ask),
        ..BASE
    },
    Page { path: "/strategies/safehouse/recruit", draw: safehouse::recruit, ..BASE },
    Page { path: "/strategies/profile", draw: profile::index, member_asks: Some(shell::reputation_ask), ..BASE },
    Page {
        path: "/strategies/profile/reputation",
        draw: profile::reputation,
        asks: Some(profile::standings_asks),
        ..BASE
    },
    Page { path: "/strategies/profile/settings", draw: profile::settings, ..BASE },
    Page { path: "/strategies/profile/xp", draw: profile::xp, member_asks: Some(profile::ledger_ask), ..BASE },
];
