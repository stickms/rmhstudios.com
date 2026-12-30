//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod builds;
mod explore;
mod market;
mod news;
mod settings;
mod shop;
mod themes;
mod viewer;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        explore::endpoints(),
        news::endpoints(),
        settings::endpoints(),
        viewer::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        market::endpoints(),
        builds::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
