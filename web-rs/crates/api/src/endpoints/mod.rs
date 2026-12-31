//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod coins;
mod communities;
mod creations;
mod creator;
mod discovery;
mod dunesday;
mod elections;
mod exchanges;
mod explore;
mod follows;
mod forecasting;
mod gifting;
mod groups;
mod history;
mod home;
mod homes;
mod kaikai;
mod library;
mod locker;
mod market;
mod messages;
mod news;
mod notifications;
mod post;
mod predictions;
mod preferences;
mod profile;
mod rmhladder;
mod rmhladder_offers;
mod rmhladder_reads;
mod saves;
mod savings;
mod search;
mod selling;
mod settings;
mod shop;
mod sohum;
mod staking;
mod tf2_hud;
mod tf2_loadout;
mod themes;
mod timeline;
mod viewer;
mod wagers;
mod waiting;
mod worlds;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        builds::endpoints(),
        coins::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        dunesday::endpoints(),
        elections::endpoints(),
        exchanges::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        forecasting::endpoints(),
        gifting::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        homes::endpoints(),
        kaikai::endpoints(),
        library::endpoints(),
        locker::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        rmhladder::endpoints(),
        rmhladder_offers::endpoints(),
        rmhladder_reads::endpoints(),
        saves::endpoints(),
        savings::endpoints(),
        search::endpoints(),
        selling::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        sohum::endpoints(),
        staking::endpoints(),
        tf2_hud::endpoints(),
        tf2_loadout::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
        wagers::endpoints(),
        waiting::endpoints(),
        worlds::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
