//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod canvas;
mod communities;
mod community_about;
mod community_goals;
mod community_guard;
mod community_mod;
mod context_notes;
mod creations;
mod creator;
mod discovery;
mod explore;
mod feeds;
mod follow_lists;
mod follows;
mod friendly;
mod gifting;
mod groups;
mod guides;
mod history;
mod home;
mod library;
mod lists;
mod market;
mod messages;
mod news;
mod notifications;
mod photo;
mod post;
mod predictions;
mod preferences;
mod profile;
mod profile_reads;
mod requests;
mod saves;
mod search;
mod settings;
mod shop;
mod stamps;
mod themes;
mod timeline;
mod viewer;
mod waiting;
mod webrings;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        builds::endpoints(),
        canvas::endpoints(),
        communities::endpoints(),
        community_about::endpoints(),
        community_goals::endpoints(),
        community_mod::endpoints(),
        context_notes::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        explore::endpoints(),
        feeds::endpoints(),
        follow_lists::endpoints(),
        follows::endpoints(),
        friendly::endpoints(),
        gifting::endpoints(),
        groups::endpoints(),
        guides::endpoints(),
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        lists::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        photo::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        profile_reads::endpoints(),
        requests::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        stamps::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        webrings::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
