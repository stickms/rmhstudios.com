//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod creations;
mod creator;
mod discovery;
mod explore;
mod history;
mod home;
mod library;
mod market;
mod news;
mod post;
mod predictions;
mod preferences;
mod saves;
mod settings;
mod shop;
mod themes;
mod timeline;
mod viewer;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        builds::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        explore::endpoints(),
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        market::endpoints(),
        news::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        saves::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
