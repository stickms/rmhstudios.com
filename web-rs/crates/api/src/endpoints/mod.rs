//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod communities;
mod creations;
mod creator;
pub(crate) mod datacenter;
mod developer_console;
mod discovery;
mod explore;
mod follows;
mod globeset;
mod groups;
mod handles;
mod history;
mod home;
mod library;
mod market;
mod memory;
mod messages;
mod news;
mod notifications;
mod post;
mod predictions;
mod preferences;
mod presence;
mod profile;
mod rebar;
mod rmhcode;
mod rideshare;
mod saved_replies;
mod saves;
mod search;
mod settings;
mod shop;
mod themes;
mod timeline;
mod translate;
mod v1;
mod v1_body;
mod v1_content;
mod v1_me;
mod v1_mine;
mod v1_search;
mod v1_social;
mod velum2099;
mod v1_webhooks;
mod v1_write_decks;
mod v1_write_own;
mod v1_write_play;
mod viewer;
mod waiting;
mod wiki_sso;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    let mut all: Vec<Endpoint> = [
        builds::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        datacenter::endpoints(),
        developer_console::endpoints(),
        discovery::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        globeset::endpoints(),
        groups::endpoints(),
        handles::endpoints(),
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        market::endpoints(),
        memory::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        presence::endpoints(),
        profile::endpoints(),
        rebar::endpoints(),
        rmhcode::endpoints(),
        rideshare::endpoints(),
        saved_replies::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        translate::endpoints(),
        v1::endpoints(),
        v1_content::endpoints(),
        v1_me::endpoints(),
        v1_mine::endpoints(),
        v1_search::endpoints(),
        v1_social::endpoints(),
        velum2099::endpoints(),
        v1_write_decks::endpoints(),
        v1_write_own::endpoints(),
        v1_write_play::endpoints(),
        v1_webhooks::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        wiki_sso::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect();
    all.extend(crate::developer::preflights(&all));
    all
}
