//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod achievements;
mod activity;
mod admin;
mod altair;
mod arcade;
mod battlepass;
mod bingo;
mod blog;
mod bookmarks;
mod books;
mod build_talk;
mod builds;
mod calc;
mod calls;
mod cards;
mod communities;
mod creations;
mod creator;
mod cursed_logic;
mod daily_puzzles;
mod deadlock;
mod decks;
mod delight;
mod discovery;
mod doctrine;
mod dream_rift;
mod emoji;
mod engagement;
mod explore;
mod feed_controls;
mod feed_tools;
mod follows;
mod gabriels_horn;
mod games;
mod groups;
mod history;
mod home;
mod hunt;
mod inbox;
mod laundry_sort;
mod leaderboards;
mod library;
mod lights_out;
mod marathon_lists;
mod market;
pub(crate) mod med;
mod med_detail;
mod med_flows;
mod med_insight;
mod med_lists;
mod med_member;
mod med_public;
mod med_release;
mod med_secondaries;
mod messages;
mod neon_driftway;
mod news;
mod nightrail;
mod notifications;
mod personas;
mod planner;
mod playlists;
mod post;
mod post_actions;
mod post_extras;
mod post_states;
mod predictions;
mod preferences;
mod profile;
mod push;
mod qotd;
mod ranked;
mod reading;
mod recipes;
mod referrals;
mod reminders;
mod removal;
mod research;
mod review;
mod rmhcharacters;
mod rmhtype;
mod saves;
mod scheduled;
mod search;
mod series;
mod settings;
mod shop;
mod signal_forge;
mod sitewide_announcement;
mod slice_it;
mod speedrun;
mod streak;
mod studio;
mod study;
mod studying;
mod temple_of_joy;
mod themes;
mod timeline;
mod today;
mod tournaments;
mod tube;
mod vega;
mod versecraft;
mod vibe;
mod viewer;
mod void_breaker;
mod waiting;
mod wheel;

/// Written, and not compared with Node yet: **Node goes on answering them**. A line goes when its cases pass
/// (testing/integration/rust-api). Nothing that is written is live before that.
const UNPROVEN: &[&str] = &[
    "GET /api/deadlock/community-builds",
    "GET /api/deadlock/member-builds/$slug",
    "GET /api/deadlock/my-builds",
    "GET /api/study/decks",
    "GET /api/study/decks/$id",
    "PATCH /api/study/decks/$id",
    "POST /api/study/decks/$id/clone",
    "GET /api/study/decks/$id/editors",
    "DELETE /api/study/decks/$id/editors/$userId",
    "POST /api/study/decks/$id/leave",
    "PUT /api/study/decks/$id/order",
    "GET /api/study/decks/$id/pace",
    "PATCH /api/study/decks/$id/pace",
    "DELETE /api/study/decks/$id/rating",
    "GET /api/study/decks/$id/rating",
    "PUT /api/study/decks/$id/rating",
    "GET /api/study/decks/$id/review",
    "GET /api/study/marketplace",
    "GET /api/study/reminders",
    "PUT /api/study/reminders",
    "GET /api/study/review",
    "GET /api/study/stats",
    "GET /api/toolbox/bingo-sets",
    "POST /api/toolbox/bingo-sets",
    "DELETE /api/toolbox/bingo-sets/$id",
    "GET /api/toolbox/bingo-sets/$id",
    "PATCH /api/toolbox/bingo-sets/$id",
    "PUT /api/toolbox/bingo-sets/$id",
    "DELETE /api/toolbox/bingo-sets/$id/people",
    "GET /api/toolbox/bingo-sets/$id/people",
    "GET /api/toolbox/bingo-sets/public",
];
mod wishlist;
mod wrapped;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        books::endpoints(),
        admin::endpoints(),
        bookmarks::endpoints(),
        activity::endpoints(),
        blog::endpoints(),
        build_talk::endpoints(),
        builds::endpoints(),
        calls::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        deadlock::endpoints(),
        delight::endpoints(),
        discovery::endpoints(),
        doctrine::endpoints(),
        achievements::endpoints(),
        altair::endpoints(),
        arcade::endpoints(),
        battlepass::endpoints(),
        cards::endpoints(),
        cursed_logic::endpoints(),
        daily_puzzles::endpoints(),
        dream_rift::endpoints(),
        emoji::endpoints(),
        engagement::endpoints(),
        explore::endpoints(),
        feed_controls::endpoints(),
        feed_tools::endpoints(),
        follows::endpoints(),
        gabriels_horn::endpoints(),
        games::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        inbox::endpoints(),
        laundry_sort::endpoints(),
        leaderboards::endpoints(),
        hunt::endpoints(),
        library::endpoints(),
        lights_out::endpoints(),
        marathon_lists::endpoints(),
        market::endpoints(),
        med_lists::endpoints(),
        med_member::endpoints(),
        med_detail::endpoints(),
        med_flows::endpoints(),
        med_insight::endpoints(),
        med_secondaries::endpoints(),
        med_public::endpoints(),
        messages::endpoints(),
        neon_driftway::endpoints(),
        news::endpoints(),
        nightrail::endpoints(),
        notifications::endpoints(),
        playlists::endpoints(),
        personas::endpoints(),
        post::endpoints(),
        post_actions::endpoints(),
        post_extras::endpoints(),
        post_states::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        reading::endpoints(),
        research::endpoints(),
        ranked::endpoints(),
        rmhtype::endpoints(),
        push::endpoints(),
        qotd::endpoints(),
        referrals::endpoints(),
        reminders::endpoints(),
        removal::endpoints(),
        rmhcharacters::endpoints(),
        saves::endpoints(),
        scheduled::endpoints(),
        search::endpoints(),
        series::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        slice_it::endpoints(),
        signal_forge::endpoints(),
        speedrun::endpoints(),
        streak::endpoints(),
        temple_of_joy::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        tube::endpoints(),
        tournaments::endpoints(),
        vega::endpoints(),
        sitewide_announcement::endpoints(),
        studio::endpoints(),
        today::endpoints(),
        versecraft::endpoints(),
        vibe::endpoints(),
        viewer::endpoints(),
        void_breaker::endpoints(),
        waiting::endpoints(),
        study::endpoints(),
        recipes::endpoints(),
        planner::endpoints(),
        decks::endpoints(),
        review::endpoints(),
        studying::endpoints(),
        bingo::endpoints(),
        calc::endpoints(),
        wheel::endpoints(),
        wrapped::endpoints(),
        wishlist::endpoints(),
    ]
    .into_iter()
    .flatten()
    .filter(|endpoint| !UNPROVEN.contains(&&*format!("{} {}", endpoint.method, endpoint.path)))
    .collect()
}
