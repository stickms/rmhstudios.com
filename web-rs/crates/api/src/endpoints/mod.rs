//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod communities;
mod creations;
mod creator;
mod discovery;
mod emoji;
mod engagement;
mod explore;
mod feed_tools;
mod follows;
mod groups;
mod history;
mod home;
mod library;
mod market;
mod messages;
mod news;
mod notifications;
mod post;
mod post_actions;
mod predictions;
mod preferences;
mod profile;
mod reminders;
mod saves;
mod search;
mod series;
mod settings;
mod shop;
mod themes;
mod timeline;
mod versecraft;
mod vibe;
mod viewer;
mod waiting;
mod wrapped;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        builds::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        emoji::endpoints(),
        engagement::endpoints(),
        explore::endpoints(),
        feed_tools::endpoints(),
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
        post_actions::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        reminders::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        series::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        versecraft::endpoints(),
        vibe::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        wrapped::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
