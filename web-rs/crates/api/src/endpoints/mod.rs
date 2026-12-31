//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod admin_uploads;
mod builds;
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
mod media_files;
mod messages;
mod news;
mod notifications;
mod outside;
mod post;
mod predictions;
mod preferences;
mod profile;
mod saves;
mod search;
mod settings;
mod shop;
mod streams;
mod themes;
mod timeline;
mod uploads;
mod viewer;
mod waiting;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        admin_uploads::endpoints(),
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
        media_files::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        outside::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        streams::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        uploads::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
