//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod creations;
mod creator;
mod explore;
mod market;
mod news;
mod post;
mod predictions;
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
        explore::endpoints(),
        market::endpoints(),
        news::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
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
