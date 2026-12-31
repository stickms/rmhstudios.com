//! The addresses under `/api/og/` (`lib/og/api/`), a file for each family of cards.

mod sections;

use std::sync::Arc;

use site_api::endpoint::Endpoint;

use crate::Env;

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let mut all = Vec::new();
    all.extend(sections::endpoints(env));
    all
}
