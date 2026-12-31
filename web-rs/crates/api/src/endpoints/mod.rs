//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod bingo;
mod books;
mod builds;
mod calc;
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
mod post;
mod predictions;
mod preferences;
mod profile;
mod reading;
mod recipes;
mod research;
mod review;
mod saves;
mod schedule;
mod search;
mod settings;
mod shop;
mod study;
mod studying;
mod themes;
mod timeline;
mod viewer;
mod waiting;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        books::endpoints(),
        builds::endpoints(),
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
        viewer::endpoints(),
        waiting::endpoints(),
        study::endpoints(),
        recipes::endpoints(),
        planner::endpoints(),
        decks::endpoints(),
        review::endpoints(),
        studying::endpoints(),
        bingo::endpoints(),
        schedule::endpoints(),
        calc::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
