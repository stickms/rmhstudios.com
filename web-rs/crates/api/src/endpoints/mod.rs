//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod communities;
mod explore;
mod follows;
mod groups;
mod messages;
mod news;
mod notifications;
mod profile;
mod search;
mod settings;
mod viewer;
mod waiting;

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
        waiting::endpoints(),
        groups::endpoints(),
        notifications::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
