//! `rmh-box`: RMHbox's server, on the port and path the Node one has.

use std::process::ExitCode;

use rmhbox_server::config::Config;
use rmhbox_server::{log, server};
use serde_json::json;
use tokio::signal::unix::{SignalKind, signal};

/// One thread, as the Node server has: events are taken in the order they come.
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cfg = Config::from_env();
    if cfg.cors_origin.is_empty() {
        log::error(
            "fatal_missing_cors",
            json!({ "message": "CORS_ORIGIN must be set (RMHBOX_CORS_ORIGIN or SOCKET_CORS_ORIGIN)" }),
        );
        return ExitCode::FAILURE;
    }
    let (Ok(mut term), Ok(mut int)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) else {
        return ExitCode::FAILURE;
    };
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", cfg.port)).await {
        Ok(listener) => listener,
        Err(e) => {
            log::error("listen_failed", json!({ "port": cfg.port, "error": e.to_string() }));
            return ExitCode::FAILURE;
        }
    };
    let stop = async move {
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
    };
    match server::serve(cfg, listener, stop).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error("server_failed", json!({ "error": e.to_string() }));
            ExitCode::FAILURE
        }
    }
}
