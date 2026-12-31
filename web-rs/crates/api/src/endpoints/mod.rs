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
mod history;
mod home;
mod library;
mod market;
mod messages;
mod news;
mod notifications;
mod openapi;
mod post;
mod predictions;
mod preferences;
mod presence;
mod profile;
mod saved_replies;
mod saves;
mod search;
mod settings;
mod shop;
mod themes;
mod timeline;
mod v1;
mod v1_content;
mod v1_me;
mod v1_social;
mod velum2099;
mod viewer;
mod waiting;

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
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        openapi::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        presence::endpoints(),
        profile::endpoints(),
        saved_replies::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        v1::endpoints(),
        v1_content::endpoints(),
        v1_me::endpoints(),
        v1_social::endpoints(),
        velum2099::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect();
    all.extend(crate::developer::preflights(&all));
    all
}
