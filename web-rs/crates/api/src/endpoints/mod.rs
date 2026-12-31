//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod achievements;
mod altair;
mod arcade;
mod battlepass;
mod builds;
mod cards;
mod communities;
mod creations;
mod creator;
mod cursed_logic;
mod daily_puzzles;
mod discovery;
mod dream_rift;
mod explore;
mod follows;
mod gabriels_horn;
mod games;
mod groups;
mod history;
mod home;
mod hunt;
mod laundry_sort;
mod leaderboards;
mod library;
mod lights_out;
mod marathon_lists;
mod market;
mod messages;
mod neon_driftway;
mod news;
mod nightrail;
mod notifications;
mod post;
mod predictions;
mod preferences;
mod profile;
mod ranked;
mod rmhtype;
mod saves;
mod search;
mod settings;
mod shop;
mod signal_forge;
mod slice_it;
mod speedrun;
mod streak;
mod temple_of_joy;
mod themes;
mod timeline;
mod tournaments;
mod vega;
mod viewer;
mod void_breaker;
mod waiting;
mod wheel;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        achievements::endpoints(),
        altair::endpoints(),
        arcade::endpoints(),
        battlepass::endpoints(),
        builds::endpoints(),
        cards::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        cursed_logic::endpoints(),
        daily_puzzles::endpoints(),
        discovery::endpoints(),
        dream_rift::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        gabriels_horn::endpoints(),
        games::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        laundry_sort::endpoints(),
        leaderboards::endpoints(),
        hunt::endpoints(),
        library::endpoints(),
        lights_out::endpoints(),
        marathon_lists::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        neon_driftway::endpoints(),
        news::endpoints(),
        nightrail::endpoints(),
        notifications::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        ranked::endpoints(),
        rmhtype::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        slice_it::endpoints(),
        signal_forge::endpoints(),
        speedrun::endpoints(),
        streak::endpoints(),
        temple_of_joy::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        tournaments::endpoints(),
        vega::endpoints(),
        viewer::endpoints(),
        void_breaker::endpoints(),
        waiting::endpoints(),
        wheel::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
