//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod discovery;
mod explore;
mod history;
mod home;
mod library;
mod news;
mod preferences;
mod saves;
mod settings;
mod viewer;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        discovery::endpoints(),
        explore::endpoints(),
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        news::endpoints(),
        preferences::endpoints(),
        saves::endpoints(),
        settings::endpoints(),
        viewer::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
