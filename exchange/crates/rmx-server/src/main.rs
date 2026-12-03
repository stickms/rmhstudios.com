//! rmx-server binary. Env: `DATABASE_URL`, `RMX_INTERNAL_SECRET`, `RMX_PORT` (7020), `RMX_BIND`
//! (127.0.0.1; the Docker image sets 0.0.0.0 inside its private network), `RMX_SEASON_SEED` (optional).

use rmx_server::{App, Config};

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn die(msg: &str) -> ! {
    eprintln!("rmx-server: {msg}");
    std::process::exit(2);
}

#[tokio::main]
async fn main() {
    let secret = env("RMX_INTERNAL_SECRET").unwrap_or_else(|| die("RMX_INTERNAL_SECRET is required"));
    let database_url = env("DATABASE_URL").unwrap_or_else(|| die("DATABASE_URL is required"));
    let season_seed =
        env("RMX_SEASON_SEED").map(|s| s.parse().unwrap_or_else(|_| die("RMX_SEASON_SEED must be an unsigned integer")));
    let port: u16 = env("RMX_PORT").map_or(7020, |p| p.parse().unwrap_or_else(|_| die("RMX_PORT must be a port")));
    let bind = env("RMX_BIND").unwrap_or_else(|| "127.0.0.1".into());

    let app = App::start(Config { database_url, secret, season_seed, ticking: true })
        .await
        .unwrap_or_else(|e| die(&format!("startup failed: {e}")));
    let listener = tokio::net::TcpListener::bind((bind.as_str(), port))
        .await
        .unwrap_or_else(|e| die(&format!("cannot bind {bind}:{port}: {e}")));
    eprintln!("rmx-server: listening on {bind}:{port}");
    let shutdown = async {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    };
    if let Err(e) = axum::serve(listener, app.router.clone()).with_graceful_shutdown(shutdown).await {
        eprintln!("rmx-server: server error: {e}");
    }
    app.stop(true).await;
    eprintln!("rmx-server: stopped");
}
