//! `server/rmhtube/config.ts`: the same variables, the same defaults.

use std::env;

/// `envInt`: an invalid setting falls back.
fn int(key: &str, fallback: u64, min: u64, max: u64) -> u64 {
    let raw = env::var(key).unwrap_or_default();
    let raw = raw.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return fallback;
    }
    raw.parse().ok().filter(|value| (min..=max).contains(value)).unwrap_or(fallback)
}

fn any(key: &str, fallback: u64) -> u64 {
    int(key, fallback, 1, 2_147_483_647)
}

fn text(key: &str) -> Option<String> {
    env::var(key).ok()
}

pub const DEFAULT_MAX_MEMBERS: u32 = 20;
pub const ABSOLUTE_MAX_MEMBERS: u32 = 50;
pub const MAX_QUEUE_SIZE: usize = 100;
pub const CHAT_MAX_LENGTH: usize = 300;
pub const CHAT_HISTORY_LENGTH: usize = 200;
pub const PEER_WAIT_MAX_MS: i64 = 20_000;
pub const PEER_WAIT_COOLDOWN_MS: i64 = 60_000;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub socket_path: String,
    pub cors_origin: String,
    pub max_buffer: usize,
    pub ping_interval: u64,
    pub ping_timeout: u64,
    pub heartbeat_ms: u64,
    pub idle_timeout_ms: i64,
    pub empty_timeout_ms: i64,
    pub grace_ms: u64,
    pub leader_failover_ms: u64,
    pub end_grace_s: f64,
    pub gc_interval_ms: u64,
    pub shutdown_timeout_ms: u64,
    pub database_url: String,
    pub pool_size: usize,
    pub redis_url: Option<String>,
    pub protocol_strict: bool,
    pub metrics_token: Option<String>,
}

impl Config {
    pub fn read() -> Config {
        let mut socket_path = text("RMHTUBE_SOCKET_PATH").unwrap_or_else(|| "/rmhtube-ws/".to_owned());
        // socket.io ends the path with a slash itself.
        if !socket_path.ends_with('/') {
            socket_path.push('/');
        }
        let set = |key: &str| text(key).filter(|value| !value.is_empty());
        Config {
            port: int("RMHTUBE_PORT", 7003, 1, 65_535) as u16,
            socket_path,
            cors_origin: text("RMHTUBE_CORS_ORIGIN").unwrap_or_else(|| set("SOCKET_CORS_ORIGIN").unwrap_or_default()),
            max_buffer: any("RMHTUBE_MAX_BUFFER", 1_048_576) as usize,
            ping_interval: any("RMHTUBE_PING_INTERVAL", 25_000),
            ping_timeout: any("RMHTUBE_PING_TIMEOUT", 20_000),
            heartbeat_ms: any("RMHTUBE_SYNC_HEARTBEAT_MS", 2_000),
            idle_timeout_ms: any("RMHTUBE_IDLE_TIMEOUT", 30 * 60 * 1000) as i64,
            empty_timeout_ms: any("RMHTUBE_EMPTY_TIMEOUT", 5 * 60 * 1000) as i64,
            grace_ms: any("RMHTUBE_GRACE_MS", 120_000),
            leader_failover_ms: any("RMHTUBE_LEADER_FAILOVER_MS", 8_000),
            end_grace_s: any("RMHTUBE_END_GRACE_S", 4) as f64,
            gc_interval_ms: any("RMHTUBE_GC_INTERVAL", 60_000),
            shutdown_timeout_ms: any("RMHTUBE_SHUTDOWN_TIMEOUT", 10_000),
            database_url: text("DATABASE_URL").unwrap_or_default(),
            // Node opens two pools, one for sessions and one for the rest. This is one, of both sizes.
            pool_size: (any("SERVER_DB_POOL_SIZE", 5) + any("AUTH_DB_POOL_SIZE", 4)) as usize,
            redis_url: set("REDIS_URL").or_else(|| set("REDIS_CONNECTION_STRING")),
            protocol_strict: matches!(text("SOCKET_PROTOCOL_STRICT").as_deref(), Some("1" | "true")),
            metrics_token: set("INTERNAL_METRICS_TOKEN"),
        }
    }
}
