//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod communities;
mod explore;
mod follows;
mod messages;
mod news;
mod profile;
mod search;
mod settings;
mod viewer;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        explore::endpoints(),
        news::endpoints(),
        settings::endpoints(),
        viewer::endpoints(),
        communities::endpoints(),
        follows::endpoints(),
        messages::endpoints(),
        profile::endpoints(),
        search::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
