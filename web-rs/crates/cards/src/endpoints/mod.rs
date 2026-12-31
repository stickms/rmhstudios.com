//! The addresses under `/api/og/` (`lib/og/api/`), a file for each family of cards.

mod documents;
mod entries;
mod figures;
mod posts;
mod profiles;
mod sections;
mod sohum;
mod tracker;

use std::sync::Arc;

use site_api::endpoint::Endpoint;

use crate::Env;

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let mut all = Vec::new();
    all.extend(sections::endpoints(env));
    all.extend(entries::endpoints(env));
    all.extend(profiles::endpoints(env));
    all.extend(sohum::endpoints(env));
    all.extend(figures::endpoints(env));
    all.extend(documents::endpoints(env));
    all.extend(tracker::endpoints(env));
    all.extend(posts::endpoints(env));
    all
}
