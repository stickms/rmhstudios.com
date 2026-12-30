//! `index.ts`: the socket.io server around the [`Hub`].

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use serde_json::{Value, json};
use socketioxide::SocketIo;
use socketioxide::extract::{Event, SocketRef, TryData};
use socketioxide::handler::ConnectHandler;
use tokio::sync::{Notify, mpsc};
use tower_http::cors::CorsLayer;

use crate::auth::{self, AUTH_CACHE_TTL_MS, Auth, Refused, Watch};
use crate::config::Config;
use crate::db::Db;
use crate::instances::Instances;
use crate::hub::{Effect, Hub, Identity, Job};
use crate::log::{self, now_ms};
use crate::packs;
use crate::store::{RedisStore, StoredLobby};

enum Stored {
    Save(Box<StoredLobby>),
    Remove(String),
}

pub struct Server {
    hub: Mutex<Hub>,
    sockets: Mutex<HashMap<String, SocketRef>>,
    wake: Notify,
    auth: Auth,
    db: Option<Arc<Db>>,
    instances: Instances,
    /// Writes go one after another, so that a removal is not overtaken by a save.
    store: Option<mpsc::UnboundedSender<Stored>>,
    started: u64,
    connections: AtomicU64,
}

/// What a socket carries from its handshake.
#[derive(Clone)]
struct Session {
    who: Identity,
    watch: Watch,
    checked: Arc<AtomicU64>,
    checking: Arc<AtomicBool>,
}

impl Server {
    fn hub(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn sockets(&self) -> MutexGuard<'_, HashMap<String, SocketRef>> {
        self.sockets.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Calls into the hub and carries out what it says, in the order it said it.
    fn with(self: &Arc<Self>, call: impl FnOnce(&mut Hub, u64)) {
        let mut closing = Vec::new();
        {
            let mut hub = self.hub();
            call(&mut hub, now_ms());
            for effect in hub.take() {
                match effect {
                    Effect::Emit { to, event, data } => {
                        let sockets = self.sockets();
                        for sid in to {
                            if let Some(socket) = sockets.get(&sid)
                                && socket.emit(&event, &data).is_err()
                            {
                                log::debug("emit_dropped", json!({ "socketId": sid, "eventName": event }));
                            }
                        }
                    }
                    Effect::Close(sid) => closing.extend(self.sockets().remove(&sid)),
                    Effect::Job(job) => self.run(job),
                }
            }
        }
        // Outside the lock: cutting a socket off calls its disconnect handler.
        for socket in closing {
            let _ = socket.disconnect();
        }
        self.wake.notify_one();
    }

    fn run(self: &Arc<Self>, job: Job) {
        match job {
            Job::Save(entry) => self.write(Stored::Save(entry)),
            Job::Remove(id) => self.write(Stored::Remove(id)),
            job => {
                let server = self.clone();
                tokio::spawn(async move { server.work(job).await });
            }
        }
    }

    fn write(&self, what: Stored) {
        if let Some(store) = &self.store {
            let _ = store.send(what);
        }
    }

    async fn work(self: Arc<Self>, job: Job) {
        match job {
            Job::ChatCheck { sid, user_id, lobby_id, content } => {
                let restricted = match &self.db {
                    Some(db) => db.restricted(&user_id).await,
                    None => false,
                };
                self.with(|hub, now| hub.chat_checked(&sid, &user_id, &lobby_id, &content, restricted, now));
            }
            Job::Restricted { game, tag, user_id } => {
                let restricted = match &self.db {
                    Some(db) => db.restricted(&user_id).await,
                    None => false,
                };
                self.with(|hub, now| hub.answered(&game, tag, json!(restricted), now));
            }
            Job::Pack { game, tag, code, pack, checked } => {
                let stored = match (&self.db, packs::code(&code)) {
                    (Some(db), Some(code)) => db.pack(&code, pack).await,
                    _ => None,
                };
                let lines = if checked {
                    stored.and_then(|s| packs::usable(pack, &s)).map_or(Value::Null, |l| json!(l))
                } else {
                    stored.map_or(Value::Null, Value::Array)
                };
                self.with(|hub, now| hub.answered(&game, tag, lines, now));
            }
            Job::Fetch { game, tag, url } => {
                let answer = crate::games::wiki_race::proxy::fetch(url).await;
                self.with(|hub, now| hub.answered(&game, tag, answer, now));
            }
            Job::VoiceLocate { sid, discord_id, instance_id } => {
                let location = self.instances.locate(&discord_id, &instance_id).await;
                self.with(|hub, now| hub.voice_located(&sid, location, now));
            }
            Job::Persist(record) => {
                if let Some(db) = &self.db {
                    db.persist(*record).await;
                }
            }
            Job::Leaderboard { sid, metric, limit } => {
                let board = match &self.db {
                    Some(db) => db.board(&metric, limit).await.map_err(|e| e.to_string()),
                    None => Err("no database".into()),
                };
                let answer = match board {
                    Ok(entries) => {
                        json!({ "total": entries.len(), "entries": entries, "period": "all-time", "metric": metric })
                    }
                    Err(error) => {
                        log::error("leaderboard_fetch_error", json!({ "error": error }));
                        json!({ "entries": [], "total": 0, "period": "all-time", "metric": "score" })
                    }
                };
                if let Some(socket) = self.sockets().get(&sid) {
                    let _ = socket.emit(rmhbox_rules::s2c::LEADERBOARD_DATA, &answer);
                }
            }
            Job::Save(_) | Job::Remove(_) => {}
        }
    }

    /// At most once in the cache's time, a socket's event has its credential read again, behind it.
    fn recheck(self: &Arc<Self>, sid: String, session: &Session) {
        if now_ms().saturating_sub(session.checked.load(Ordering::Relaxed)) < AUTH_CACHE_TTL_MS
            || session.checking.swap(true, Ordering::Relaxed)
        {
            return;
        }
        let (server, session) = (self.clone(), session.clone());
        tokio::spawn(async move {
            if let Some(status) = server.auth.revoked(&session.watch).await {
                log::warn("session_revoked_disconnect", json!({ "userId": session.who.user_id, "status": status }));
                let socket = server.sockets().get(&sid).cloned();
                if let Some(socket) = socket {
                    let _ = socket.disconnect();
                }
            }
            session.checked.store(now_ms(), Ordering::Relaxed);
            session.checking.store(false, Ordering::Relaxed);
        });
    }

    fn accept(self: &Arc<Self>, socket: SocketRef) {
        let Some(session) = socket.extensions.get::<Session>() else {
            let _ = socket.disconnect();
            return;
        };
        let sid = socket.id.to_string();
        self.connections.fetch_add(1, Ordering::Relaxed);
        self.sockets().insert(sid.clone(), socket.clone());

        let server = self.clone();
        let heard = session.clone();
        socket.on_fallback(async move |socket: SocketRef, Event(event): Event, TryData(data): TryData<Value>| {
            let sid = socket.id.to_string();
            server.recheck(sid.clone(), &heard);
            let data = data.unwrap_or(Value::Null);
            server.with(|hub, now| hub.event(&sid, &event, &data, now));
        });
        let server = self.clone();
        socket.on_disconnect(async move |socket: SocketRef| {
            let sid = socket.id.to_string();
            server.sockets().remove(&sid);
            server.with(|hub, now| hub.disconnect(&sid, now));
        });
        self.with(|hub, now| hub.connect(&sid, session.who, now));
    }

    /// The handshake: the page's protocol first, with no database, then who they are.
    async fn admit(&self, socket: SocketRef, auth: Value) -> Result<(), Refused> {
        let strict = std::env::var("SOCKET_PROTOCOL_STRICT").is_ok_and(|v| v == "1" || v == "true");
        if let Some(received) = auth::outdated(&auth, strict) {
            let told = json!({ "expected": auth::PROTOCOL_VERSION, "received": received });
            let _ = socket.emit("protocol:outdated", &told);
            log::warn("protocol_outdated", told);
            return Err(Refused::Outdated);
        }
        let parts = socket.req_parts();
        let header = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_owned);
        let peer = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_string());
        let ip = auth::handshake_ip(header, peer);
        let (who, watch) = self.auth.identify(&auth, &ip).await?;
        let checked = Arc::new(AtomicU64::new(now_ms()));
        socket.extensions.insert(Session { who, watch, checked, checking: Arc::default() });
        Ok(())
    }

    /// Runs the hub's clock.
    async fn keep_time(self: Arc<Self>) {
        loop {
            let due = self.hub().next_due().unwrap_or_else(|| now_ms() + 60_000);
            let wait = Duration::from_millis(due.saturating_sub(now_ms()).min(60_000));
            tokio::select! {
                () = tokio::time::sleep(wait) => self.with(Hub::advance),
                () = self.wake.notified() => {}
            }
        }
    }

    fn metrics(&self) -> Value {
        let (sockets, lobbies) = {
            let hub = self.hub();
            (hub.sockets(), hub.lobby_count())
        };
        let rss = std::fs::read_to_string("/proc/self/statm")
            .ok()
            .and_then(|s| s.split(' ').nth(1)?.parse::<u64>().ok())
            .map_or(0, |pages| pages * 4096);
        let now = now_ms();
        json!({
            "schema": 1,
            "generatedAt": now,
            "service": "rmhbox",
            "pid": std::process::id(),
            "hostname": std::env::var("HOSTNAME").unwrap_or_default(),
            "startedAt": self.started,
            "uptimeSec": (now - self.started) / 1000,
            "clusterWorkerId": null,
            "memory": { "rss": rss, "heapUsed": 0, "heapTotal": 0, "external": 0 },
            "gauges": { "rmhbox.sockets": sockets, "rmhbox.lobbies": lobbies },
            "counters": { "rmhbox.connections": self.connections.load(Ordering::Relaxed) },
        })
    }
}

/// Compared without telling where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (a, b)| d | (a ^ b)) == 0
}

fn json_response(status: StatusCode, body: Value) -> impl IntoResponse {
    let headers = [(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")];
    (status, headers, body.to_string())
}

async fn health(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let uptime = (now_ms() - server.started) as f64 / 1000.0;
    json_response(StatusCode::OK, json!({ "status": "ok", "uptime": uptime }))
}

async fn internal_metrics(State(server): State<Arc<Server>>, headers: HeaderMap) -> impl IntoResponse {
    let token = std::env::var("INTERNAL_METRICS_TOKEN").unwrap_or_default();
    let given = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or_default();
    if !token.is_empty() && !same(given, &token) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    json_response(StatusCode::OK, server.metrics())
}

fn cors(origin: &str) -> CorsLayer {
    let layer = CorsLayer::new().allow_methods([Method::GET, Method::POST]);
    match HeaderValue::from_str(origin) {
        Ok(_) if origin == "*" => layer.allow_origin(tower_http::cors::Any),
        Ok(origin) => layer.allow_origin(origin).allow_credentials(true),
        Err(_) => layer,
    }
}

/// Serves until `stop` ends, then saves the lobbies and goes.
pub async fn serve(
    cfg: Config,
    listener: tokio::net::TcpListener,
    stop: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let db = if cfg.database_url.is_empty() {
        None
    } else {
        let max = crate::config::env_int("SERVER_DB_POOL_SIZE", 5, 1, 1000) as u32;
        match Db::open(&cfg.database_url, max) {
            Ok(db) => Some(Arc::new(db)),
            Err(e) => {
                log::error("db_client_error", json!({ "error": e.to_string() }));
                None
            }
        }
    };
    // The plane the web tier counts its refusals on.
    let plane = ["REDIS_STATE_URL", "REDIS_URL", "REDIS_CONNECTION_STRING"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
    let redis = match plane {
        Some(url) => crate::store::connect(&url).await.ok(),
        None => None,
    };
    if cfg.discord_app_id.is_empty() {
        log::warn("discord_activity_auth_disabled", Value::Null);
    }

    let store = RedisStore::open().await;
    let mut hub = Hub::new(cfg.clone(), now_ms());
    hub.persist = store.is_some();
    if let Some(store) = &store {
        match store.load().await {
            Ok(entries) => {
                for id in hub.restore(entries) {
                    if let Err(e) = store.remove(&id).await {
                        log::warn("durable_lobby_remove_failed", json!({ "lobbyId": id, "error": e.to_string() }));
                    }
                }
            }
            Err(e) => log::warn("durable_lobbies_load_failed", json!({ "error": e.to_string() })),
        }
    }
    let (writes, mut inbox) = mpsc::unbounded_channel::<Stored>();
    let writer = store.clone().map(|store| {
        tokio::spawn(async move {
            while let Some(what) = inbox.recv().await {
                let (id, done) = match what {
                    Stored::Save(entry) => (entry.id.clone(), store.save(std::slice::from_ref(&entry)).await),
                    Stored::Remove(id) => (id.clone(), store.remove(&id).await),
                };
                if let Err(e) = done {
                    log::warn("durable_lobby_save_failed", json!({ "lobbyId": id, "error": e.to_string() }));
                }
            }
        })
    });

    let server = Arc::new(Server {
        hub: Mutex::new(hub),
        sockets: Mutex::default(),
        wake: Notify::new(),
        auth: Auth::new(db.clone(), cfg.discord_app_id.clone(), redis),
        db,
        instances: Instances::new(cfg.discord_app_id.clone(), cfg.discord_bot_token.clone()),
        store: writer.as_ref().map(|_| writes),
        started: now_ms(),
        connections: AtomicU64::new(0),
    });

    let (layer, io) = SocketIo::builder()
        .req_path(cfg.socket_path.clone())
        .ping_interval(Duration::from_millis(cfg.ping_interval_ms))
        .ping_timeout(Duration::from_millis(cfg.ping_timeout_ms))
        .max_payload(cfg.max_buffer)
        // Node keeps what a slow socket has not taken; a short queue here would drop messages.
        .max_buffer_size(1024)
        .build_layer();
    let accept = server.clone();
    let admit = server.clone();
    let handler = async move |socket: SocketRef| accept.accept(socket);
    let middleware = async move |socket: SocketRef, TryData(auth): TryData<Value>| {
        admit.admit(socket, auth.unwrap_or(Value::Null)).await
    };
    io.ns("/", handler.with(middleware));

    let app = axum::Router::new()
        .route("/health", get(health))
        .route("/internal/metrics", get(internal_metrics))
        .with_state(server.clone())
        .layer(layer)
        .layer(cors(&cfg.cors_origin));

    let clock = tokio::spawn(server.clone().keep_time());
    log::info("server_started", json!({ "port": listener.local_addr()?.port(), "socketPath": cfg.socket_path }));

    let closing = server.clone();
    let timeout = Duration::from_millis(cfg.shutdown_timeout_ms);
    let (gone, going) = tokio::sync::oneshot::channel::<()>();
    let serving = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async move {
            stop.await;
            log::info("shutdown_initiated", Value::Null);
            // No grace windows for the disconnects to come, and no game's timer goes on.
            let entries = closing.hub().shutdown();
            clock.abort();
            if let Some(store) = &store {
                match tokio::time::timeout(timeout / 2, store.save(&entries)).await {
                    Ok(Ok(())) => log::info("durable_lobbies_saved", json!({ "count": entries.len() })),
                    _ => log::warn("durable_lobbies_save_all_failed", json!({ "count": entries.len() })),
                }
            }
            let sockets: Vec<SocketRef> = closing.sockets().values().cloned().collect();
            for socket in sockets {
                let _ = socket.disconnect();
            }
            if let Some(db) = &closing.db {
                let _ = tokio::time::timeout(Duration::from_secs(2), db.pool.close()).await;
            }
            let _ = gone.send(());
        });
    tokio::select! {
        done = serving.into_future() => done,
        () = async { let _ = going.await; tokio::time::sleep(timeout).await } => {
            log::error("forced_shutdown", json!({ "reason": "timeout" }));
            Ok(())
        }
    }
}
