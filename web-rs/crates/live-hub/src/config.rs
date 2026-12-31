//! What the hub reads from the environment: `server/socket-server/config.ts`, the part that is its own.

#[derive(Clone, Default)]
pub struct Config {
    pub port: u16,
    pub path: String,
    pub cors_origin: String,
    pub max_payload: u64,
    pub ping_interval_ms: u64,
    pub ping_timeout_ms: u64,
    pub strict_protocol: bool,
    pub database_url: String,
    /// The web tier, which writes a callee's automatic reply.
    pub web_url: String,
    /// The Node hub, which holds the parties.
    pub node_url: Option<String>,
    /// What the site's own processes tell each other apart from strangers with. Without it, no party rooms.
    pub secret: Option<String>,
    /// The Discord Activity's application, and its bot (who is in an instance).
    pub discord_app_id: String,
    pub discord_bot_token: String,
    pub redis_url: Option<String>,
}

fn text(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn number(name: &str, fallback: u64) -> u64 {
    text(name).and_then(|value| value.trim().parse().ok()).filter(|n| *n > 0).unwrap_or(fallback)
}

impl Config {
    pub fn from_env() -> Config {
        let web = text("INTERNAL_API_URL")
            .or_else(|| {
                let url = url::Url::parse(&text("BETTER_AUTH_URL")?).ok()?;
                Some(url.origin().ascii_serialization())
            })
            .unwrap_or_else(|| "http://127.0.0.1:7005".to_owned());
        Config {
            port: u16::try_from(number("LIVE_HUB_PORT", 7006)).unwrap_or(7006),
            path: text("SOCKET_PATH").unwrap_or_else(|| "/socket/".to_owned()),
            cors_origin: text("SOCKET_CORS_ORIGIN").unwrap_or_default(),
            max_payload: number("SOCKET_MAX_BUFFER", 1_048_576),
            ping_interval_ms: number("SOCKET_PING_INTERVAL", 25_000),
            ping_timeout_ms: number("SOCKET_PING_TIMEOUT", 20_000),
            strict_protocol: text("SOCKET_PROTOCOL_STRICT").is_some_and(|v| v == "1" || v == "true"),
            database_url: text("DATABASE_URL").unwrap_or_default(),
            web_url: web.trim_end_matches('/').to_owned(),
            node_url: text("SOCKET_INTERNAL_URL").map(|url| url.trim_end_matches('/').to_owned()),
            secret: text("INTERNAL_API_SECRET"),
            discord_app_id: text("DISCORD_ACTIVITY_CLIENT_ID").unwrap_or_default(),
            discord_bot_token: text("DISCORD_ACTIVITY_BOT_TOKEN").unwrap_or_default(),
            redis_url: text("REDIS_URL").or_else(|| text("REDIS_CONNECTION_STRING")),
        }
    }
}
