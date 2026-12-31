//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod awards;
mod builds;
mod circle;
mod communities;
mod communities_join;
mod communities_members;
mod communities_mod;
mod community_guard;
mod census;
mod challenge;
mod communities;
mod community_pages;
mod creations;
mod creator;
mod discovery;
mod explore;
mod follows;
mod friendly;
mod gifting;
mod groups;
mod history;
mod home;
mod library;
mod lists;
mod market;
mod messages;
mod news;
mod notifications;
mod post;
mod predictions;
mod preferences;
mod profile;
mod profile_extras;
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
        awards::endpoints(),
        builds::endpoints(),
        circle::endpoints(),
        communities::endpoints(),
        communities_join::endpoints(),
        communities_members::endpoints(),
        communities_mod::endpoints(),
        census::endpoints(),
        challenge::endpoints(),
        communities::endpoints(),
        community_pages::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        friendly::endpoints(),
        gifting::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        lists::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        profile_extras::endpoints(),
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
