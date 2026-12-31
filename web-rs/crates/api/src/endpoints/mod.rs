//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod bingo;
mod bookmarks;
mod books;
mod builds;
mod calc;
mod calls;
mod communities;
mod creations;
mod creator;
mod deadlock;
mod decks;
mod discovery;
mod doctrine;
mod explore;
mod follows;
mod groups;
mod history;
mod home;
mod inbox;
mod library;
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
mod news;
mod notifications;
mod planner;
mod playlists;
mod post;
mod predictions;
mod preferences;
mod profile;
mod reading;
mod recipes;
mod research;
mod review;
mod saves;
mod search;
mod settings;
mod shop;
mod study;
mod studying;
mod themes;
mod timeline;
mod tube;
mod viewer;
mod waiting;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        books::endpoints(),
        bookmarks::endpoints(),
        builds::endpoints(),
        calls::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        deadlock::endpoints(),
        discovery::endpoints(),
        doctrine::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        inbox::endpoints(),
        library::endpoints(),
        market::endpoints(),
        med_lists::endpoints(),
        med_member::endpoints(),
        med_detail::endpoints(),
        med_flows::endpoints(),
        med_insight::endpoints(),
        med_secondaries::endpoints(),
        med_public::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        playlists::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        reading::endpoints(),
        research::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        tube::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        study::endpoints(),
        recipes::endpoints(),
        planner::endpoints(),
        decks::endpoints(),
        review::endpoints(),
        studying::endpoints(),
        bingo::endpoints(),
        calc::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
