//! `rmh-assets`: the media origin on ASSETS_PORT (7007).

use std::sync::Arc;
use std::time::Duration;

use site_assets::{LOG, handler, s3};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    site_svc::log::set_level(&site_svc::env::get_string("LOG_LEVEL", "info"));
    let fail = |what: &str, error: String| {
        LOG.error(what, &[("error", error.into())]);
        std::process::ExitCode::FAILURE
    };
    // go-services' assets refuses to start without it, though it never opens it.
    if std::env::var("DATABASE_URL").unwrap_or_default().is_empty() {
        return fail("config", "config: DATABASE_URL is required for service \"assets\"".into());
    }
    let config = match s3::load_config(|k| std::env::var(k).unwrap_or_default()) {
        Ok(c) => c,
        Err(e) => return fail("objectstore", e),
    };
    let port = site_svc::env::get_string("ASSETS_PORT", "7007");
    let store = Arc::new(s3::S3::new(config));
    match site_svc::web::serve(&port, handler(store), Duration::from_secs(30), LOG).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => fail("server", e.to_string()),
    }
}
