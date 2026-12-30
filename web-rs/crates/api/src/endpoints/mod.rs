//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod discovery;
mod explore;
mod home;
mod news;
mod preferences;
mod settings;
mod viewer;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        discovery::endpoints(),
        explore::endpoints(),
        home::endpoints(),
        news::endpoints(),
        preferences::endpoints(),
        settings::endpoints(),
        viewer::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
