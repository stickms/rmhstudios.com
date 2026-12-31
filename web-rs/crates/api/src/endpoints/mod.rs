//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod communities;
mod creations;
mod creator;
mod discovery;
mod dunesday;
mod elections;
mod explore;
mod follows;
mod groups;
mod history;
mod home;
mod homes;
mod library;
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
mod tf2_hud;
mod tf2_loadout;
mod themes;
mod timeline;
mod viewer;
mod waiting;
mod worlds;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        builds::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        dunesday::endpoints(),
        elections::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        homes::endpoints(),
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
        tf2_hud::endpoints(),
        tf2_loadout::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        worlds::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
