//! `rmh-live`: the hub for calls, group voice calls and live rooms.

use std::process::ExitCode;

use live_hub::{Config, log};
use serde_json::json;
use tokio::signal::unix::{SignalKind, signal};

/// One thread, as the Node hub has: between two waits nothing else happens, which is what its rules rest on.
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let config = Config::from_env();
    if config.cors_origin.is_empty() {
        log::error("fatal_missing_cors", json!({ "message": "SOCKET_CORS_ORIGIN environment variable is required" }));
        return ExitCode::FAILURE;
    }
    let (Ok(mut term), Ok(mut int)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) else {
        return ExitCode::FAILURE;
    };
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await {
        Ok(listener) => listener,
        Err(error) => {
            log::error("listen_failed", json!({ "port": config.port, "error": error.to_string() }));
            return ExitCode::FAILURE;
        }
    };
    let stop = async move {
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
    };
    match live_hub::serve(config, listener, stop).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error("server_failed", json!({ "error": error }));
            ExitCode::FAILURE
        }
    }
}
