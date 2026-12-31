//! `server/rmhbox/config.ts`, with the same names in the environment.

/// Invalid environment settings fall back instead of creating hot timers or unbounded pools (`envInt`).
pub fn env_int(key: &str, fallback: u64, min: u64, max: u64) -> u64 {
    let raw = std::env::var(key).unwrap_or_default();
    let raw = raw.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return fallback;
    }
    raw.parse().ok().filter(|v| (min..=max).contains(v)).unwrap_or(fallback)
}

fn env_string(key: &str, fallback: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| fallback.to_owned())
}

/// `PEER_GRACE_MS`.
pub const PEER_GRACE_MS: u64 = 15_000;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub socket_path: String,
    pub cors_origin: String,
    pub max_buffer: u64,
    pub ping_interval_ms: u64,
    pub ping_timeout_ms: u64,
    pub heartbeat_ms: u64,
    pub idle_timeout_ms: u64,
    pub absolute_timeout_ms: u64,
    pub empty_timeout_ms: u64,
    pub grace_ms: u64,
    pub gc_interval_ms: u64,
    pub shutdown_timeout_ms: u64,
    pub database_url: String,
    pub discord_app_id: String,
    pub discord_bot_token: String,
    pub data_dir: String,
}

impl Default for Config {
    /// What holds with an empty environment.
    fn default() -> Self {
        Self {
            port: 7676,
            socket_path: "/rmhbox-ws/".into(),
            cors_origin: String::new(),
            max_buffer: 1_048_576,
            ping_interval_ms: 25_000,
            ping_timeout_ms: 20_000,
            heartbeat_ms: 10_000,
            idle_timeout_ms: 15 * 60 * 1000,
            absolute_timeout_ms: 30 * 60 * 1000,
            empty_timeout_ms: 2 * 60 * 1000,
            grace_ms: PEER_GRACE_MS,
            gc_interval_ms: 60_000,
            shutdown_timeout_ms: 10_000,
            database_url: String::new(),
            discord_app_id: String::new(),
            discord_bot_token: String::new(),
            data_dir: "data/rmhbox".into(),
        }
    }
}

impl Config {
    pub fn from_env() -> Self {
        let d = Self::default();
        let int = |key: &str, fallback: u64| env_int(key, fallback, 1, 2_147_483_647);
        let cors = std::env::var("RMHBOX_CORS_ORIGIN")
            .unwrap_or_else(|_| std::env::var("SOCKET_CORS_ORIGIN").unwrap_or_default());
        Self {
            port: env_int("RMHBOX_PORT", 7676, 1, 65_535) as u16,
            socket_path: env_string("RMHBOX_SOCKET_PATH", &d.socket_path),
            cors_origin: cors,
            max_buffer: int("RMHBOX_MAX_BUFFER", d.max_buffer),
            ping_interval_ms: int("RMHBOX_PING_INTERVAL", d.ping_interval_ms),
            ping_timeout_ms: int("RMHBOX_PING_TIMEOUT", d.ping_timeout_ms),
            heartbeat_ms: int("RMHBOX_HEARTBEAT_MS", d.heartbeat_ms),
            idle_timeout_ms: int("RMHBOX_IDLE_TIMEOUT", d.idle_timeout_ms),
            absolute_timeout_ms: int("RMHBOX_ABS_TIMEOUT", d.absolute_timeout_ms),
            empty_timeout_ms: int("RMHBOX_EMPTY_TIMEOUT", d.empty_timeout_ms),
            grace_ms: int("RMHBOX_GRACE_MS", d.grace_ms),
            gc_interval_ms: int("RMHBOX_GC_INTERVAL", d.gc_interval_ms),
            shutdown_timeout_ms: int("RMHBOX_SHUTDOWN_TIMEOUT", d.shutdown_timeout_ms),
            database_url: env_string("DATABASE_URL", ""),
            discord_app_id: env_string("DISCORD_ACTIVITY_CLIENT_ID", ""),
            discord_bot_token: env_string("DISCORD_ACTIVITY_BOT_TOKEN", ""),
            data_dir: env_string("RMHBOX_DATA_DIR", &d.data_dir),
        }
    }
}
