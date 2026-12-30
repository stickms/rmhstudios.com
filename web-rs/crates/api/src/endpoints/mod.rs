//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod explore;
mod news;
mod post;
mod settings;
mod timeline;
mod viewer;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        explore::endpoints(),
        news::endpoints(),
        post::endpoints(),
        settings::endpoints(),
        timeline::endpoints(),
        viewer::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
