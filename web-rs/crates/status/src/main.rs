//! `rmh-status`: the status page on STATUS_PORT (7008).

use std::sync::Arc;
use std::time::Duration;

use site_status::{LOG, Service, config, web};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    site_svc::log::set_level(&site_svc::env::get_string("LOG_LEVEL", "info"));
    let service = Arc::new(Service::new(config::from_env()));
    service.start();
    let port = site_svc::env::get_string("STATUS_PORT", "7008");
    let served = site_svc::web::serve(&port, web::handler(service.clone()), Duration::from_secs(30), LOG).await;
    // The last flush, as Node's saveHistory on SIGTERM.
    service.prober.save();
    match served {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            LOG.error("server error", &[("error", e.to_string().into())]);
            std::process::ExitCode::FAILURE
        }
    }
}
