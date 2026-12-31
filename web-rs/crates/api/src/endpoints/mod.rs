//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod achievement_tips;
mod achievement_tracks;
mod builds;
mod communities;
mod creations;
mod creator;
mod discovery;
mod explore;
mod follows;
mod game_boards;
mod game_pages;
mod game_reviews;
mod game_saves;
mod groups;
mod history;
mod home;
mod library;
mod marathon;
mod market;
mod messages;
mod news;
mod notifications;
mod post;
mod predictions;
mod preferences;
mod profile;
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
        achievement_tracks::endpoints(),
        game_boards::endpoints(),
        game_saves::endpoints(),
        marathon::endpoints(),
        achievement_tips::endpoints(),
        game_pages::endpoints(),
        game_reviews::endpoints(),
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
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
