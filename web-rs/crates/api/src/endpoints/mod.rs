//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod calc;
mod communities;
mod creations;
mod creator;
mod discovery;
mod explore;
mod follows;
mod groups;
mod history;
mod home;
mod library;
mod market;
mod messages;
mod news;
mod notifications;
mod planner;
mod post;
mod predictions;
mod preferences;
mod profile;
mod research;
mod recipes;
mod saves;
mod search;
mod settings;
mod shop;
mod themes;
mod timeline;
mod viewer;
mod waiting;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        builds::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        research::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        recipes::endpoints(),
        planner::endpoints(),
        calc::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
