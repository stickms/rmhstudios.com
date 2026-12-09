//! rmx-server binary. Env: `DATABASE_URL`, `RMX_INTERNAL_SECRET`, `RMX_PORT` (7020), `RMX_BIND`
//! (127.0.0.1; the Docker image sets 0.0.0.0 inside its private network), `RMX_SEASON_SEED` (optional),
//! `RMX_ARCHIVE_DIR` (optional: record the research archive's book segments there), `RMX_FLOW_MULT`
//! (optional: background flow level, 1 = original calibration, default 4, clamped to 0.5-10).
//! Stream socket caps (optional, see [`rmx_server::ws::WsLimits`]): `RMX_WS_MAX_TOTAL` (1000; keep it below Apache's
//! `MaxRequestWorkers`), `RMX_WS_MAX_PER_IP` (16 per IPv4 address or IPv6 /64), `RMX_WS_MAX_PER_NET48` (64 per IPv6 /48).
//! `rmx-server health` probes a running server's `/health` on `RMX_PORT` (the distroless image has no
//! curl for the compose healthcheck) and exits 0 when it answers 200.

use rmx_server::{App, Config};

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn die(msg: &str) -> ! {
    eprintln!("rmx-server: {msg}");
    std::process::exit(2);
}

/// `GET /health` on loopback; exit 0 on HTTP 200.
fn health() -> ! {
    use std::io::{Read, Write};
    let port: u16 = env("RMX_PORT").and_then(|p| p.parse().ok()).unwrap_or(7020);
    let ok = (|| {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
        c.set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .ok()?;
        c.write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n")
            .ok()?;
        let mut head = [0u8; 12];
        c.read_exact(&mut head).ok()?;
        Some(head.ends_with(b" 200"))
    })();
    std::process::exit(if ok == Some(true) { 0 } else { 1 })
}

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("health") {
        health();
    }
    let secret =
        env("RMX_INTERNAL_SECRET").unwrap_or_else(|| die("RMX_INTERNAL_SECRET is required"));
    let database_url = env("DATABASE_URL").unwrap_or_else(|| die("DATABASE_URL is required"));
    let season_seed = env("RMX_SEASON_SEED").map(|s| {
        s.parse()
            .unwrap_or_else(|_| die("RMX_SEASON_SEED must be an unsigned integer"))
    });
    let port: u16 = env("RMX_PORT").map_or(7020, |p| {
        p.parse().unwrap_or_else(|_| die("RMX_PORT must be a port"))
    });
    let bind = env("RMX_BIND").unwrap_or_else(|| "127.0.0.1".into());
    let cap = |name: &str, default: usize| {
        env(name).map_or(default, |v| {
            v.parse()
                .ok()
                .filter(|n| *n > 0)
                .unwrap_or_else(|| die(&format!("{name} must be a positive integer")))
        })
    };
    let d = rmx_server::ws::WsLimits::default();
    let ws = rmx_server::ws::WsLimits {
        max_total: cap("RMX_WS_MAX_TOTAL", d.max_total),
        max_per_ip: cap("RMX_WS_MAX_PER_IP", d.max_per_ip),
        max_per_net48: cap("RMX_WS_MAX_PER_NET48", d.max_per_net48),
        ..d
    };

    let app = App::start(Config {
        database_url,
        secret,
        season_seed,
        ticking: true,
        ws,
        archive_dir: env("RMX_ARCHIVE_DIR").map(Into::into),
    })
    .await
    .unwrap_or_else(|e| die(&format!("startup failed: {e}")));
    let listener = tokio::net::TcpListener::bind((bind.as_str(), port))
        .await
        .unwrap_or_else(|e| die(&format!("cannot bind {bind}:{port}: {e}")));
    eprintln!("rmx-server: listening on {bind}:{port}");
    let shutdown = async {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("signal");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    };
    if let Err(e) = axum::serve(listener, app.router.clone())
        .with_graceful_shutdown(shutdown)
        .await
    {
        eprintln!("rmx-server: server error: {e}");
    }
    app.stop(true).await;
    eprintln!("rmx-server: stopped");
}
