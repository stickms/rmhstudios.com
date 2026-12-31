//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod awards;
mod builds;
mod canvas;
mod census;
mod challenge;
mod circle;
mod communities;
mod communities_admin;
mod communities_join;
mod communities_members;
mod communities_mod;
mod communities_ownership;
mod community_goals;
mod community_guard;
mod community_pages;
mod context_notes;
mod creations;
mod creator;
mod discovery;
mod events;
mod explore;
mod feeds;
mod follows;
mod friendly;
mod gifting;
mod groups;
mod guides;
mod history;
mod home;
mod jam_entries;
mod jams;
mod library;
mod lists;
mod market;
mod messages;
mod news;
mod notifications;
mod office_hours;
mod photo;
mod post;
mod predictions;
mod preferences;
mod profile;
mod profile_extras;
mod read_alongs;
mod recurring;
mod requests;
mod reviews;
mod saves;
mod search;
mod settings;
mod shop;
mod spaces;
mod stamps;
mod streams;
mod themes;
mod timeline;
mod viewer;
mod waiting;
mod webrings;
mod when;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        awards::endpoints(),
        builds::endpoints(),
        circle::endpoints(),
        canvas::endpoints(),
        communities::endpoints(),
        communities_admin::endpoints(),
        communities_join::endpoints(),
        communities_members::endpoints(),
        communities_mod::endpoints(),
        communities_ownership::endpoints(),
        census::endpoints(),
        challenge::endpoints(),
        community_pages::endpoints(),
        context_notes::endpoints(),
        community_goals::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        events::endpoints(),
        explore::endpoints(),
        feeds::endpoints(),
        follows::endpoints(),
        friendly::endpoints(),
        gifting::endpoints(),
        groups::endpoints(),
        guides::endpoints(),
        history::endpoints(),
        home::endpoints(),
        jam_entries::endpoints(),
        jams::endpoints(),
        library::endpoints(),
        lists::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        office_hours::endpoints(),
        photo::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        profile_extras::endpoints(),
        read_alongs::endpoints(),
        recurring::endpoints(),
        requests::endpoints(),
        reviews::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        spaces::endpoints(),
        stamps::endpoints(),
        streams::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        webrings::endpoints(),
        when::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
