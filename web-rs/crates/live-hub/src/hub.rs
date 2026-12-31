//! The server: the handshake, who is in which socket.io room, and what a socket's events and its end lead to.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::serve::ListenerExt;
use serde_json::{Value, json};
use site_api::db::Db;
use site_api::js::At;
use socketioxide::SocketIo;
use socketioxide::extract::{AckSender, Event, SocketRef, TryData};
use socketioxide::handler::ConnectHandler;
use socketioxide::socket::Sid;
use tower_http::cors::CorsLayer;

use crate::auth::{self, CACHE_MS, Found, Member, Sessions};
use crate::calls::Calls;
use crate::config::Config;
use crate::discord::{self, Discord, Identity};
use crate::groups::Groups;
use crate::limit::Limits;
use crate::log;
use crate::outside::Outside;
use crate::spaces::Spaces;
use crate::store::Store;

/// Which of the two kinds of call somebody is in.
#[derive(Clone, Copy, PartialEq)]
pub enum Busy {
    Call,
    Room,
}

/// Everything the hub holds in memory. Never kept locked over a wait.
#[derive(Default)]
pub struct World {
    pub limits: Limits,
    /// `busy-registry.ts`: one microphone, one call.
    busy: HashMap<String, (Busy, String)>,
    pub calls: Calls,
    pub groups: Groups,
    pub spaces: Spaces,
    pub games: crate::games::States,
    serial: u64,
}

impl World {
    /// A number no other call of this has given.
    pub fn serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    pub fn claim(&mut self, user_id: &str, kind: Busy, id: &str) -> bool {
        match self.busy.get(user_id) {
            Some((held, at)) => *held == kind && at == id,
            None => {
                self.busy.insert(user_id.to_owned(), (kind, id.to_owned()));
                true
            }
        }
    }

    pub fn release(&mut self, user_id: &str, id: &str) {
        if self.busy.get(user_id).is_some_and(|(_, at)| at == id) {
            self.busy.remove(user_id);
        }
    }

    pub fn busy_with(&self, user_id: &str) -> Option<&str> {
        self.busy.get(user_id).map(|(_, id)| id.as_str())
    }
}

/// What a socket carries from its handshake.
#[derive(Clone)]
pub struct Session {
    pub member: Option<Member>,
    token: Option<String>,
    discord: Option<Arc<Identity>>,
    checked: Arc<AtomicI64>,
    checking: Arc<AtomicBool>,
}

/// A connected socket and who it is.
#[derive(Clone)]
pub struct Who {
    pub socket: SocketRef,
    pub member: Option<Member>,
    /// Set for a Discord Activity's socket. With no member it is a guest.
    pub discord: Option<Arc<Identity>>,
    /// The event in hand came with no argument at all, which `null` is not.
    pub bare: bool,
    /// Its acknowledgement, to be answered once.
    pub answer: Option<Arc<Mutex<Option<AckSender>>>>,
}

impl Who {
    pub fn ack(&self, data: &Value) {
        let sender = self.answer.as_ref().and_then(|a| a.lock().unwrap_or_else(PoisonError::into_inner).take());
        if let Some(sender) = sender {
            let _ = sender.send(data);
        }
    }

    pub fn sid(&self) -> Sid {
        self.socket.id
    }

    /// The member's id, or nothing.
    pub fn user_id(&self) -> &str {
        self.member.as_ref().map_or("", |m| &m.id)
    }

    pub fn name(&self) -> &str {
        self.member.as_ref().map_or("Player", |m| &m.name)
    }

    pub fn image(&self) -> Option<String> {
        self.member.as_ref().and_then(|m| m.image.clone())
    }

    pub fn emit(&self, event: &str, data: &Value) {
        let _ = self.socket.emit(event, data);
    }
}

pub struct Hub {
    pub io: SocketIo,
    pub store: Store,
    pub db: Db,
    pub sessions: Sessions,
    pub discord: Discord,
    pub outside: Outside,
    world: Mutex<World>,
    /// Writes that are still on their way, waited for before the process ends.
    pub writing: AtomicUsize,
    strict: bool,
    started: Instant,
}

pub fn user_room(user_id: &str) -> String {
    format!("user:{user_id}")
}

pub fn now() -> u64 {
    At::now().0 as u64
}

impl Hub {
    /// Whether a request came with the site's internal secret. Never, when there is none.
    fn is_node(&self, headers: &HeaderMap) -> bool {
        let given = headers.get("x-internal-secret").and_then(|v| v.to_str().ok());
        self.outside.secret().is_some_and(|secret| given.is_some_and(|given| same(given, secret)))
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The sockets in a room, without those that are gone and not yet taken out of it.
    pub fn sockets_in(&self, room: &str) -> Vec<SocketRef> {
        self.io.to(room.to_owned()).sockets().into_iter().filter(|s| s.connected()).collect()
    }

    pub fn to_room(&self, room: &str, event: &str, data: &Value) {
        for socket in self.sockets_in(room) {
            let _ = socket.emit(event, data);
        }
    }

    pub fn to_user(&self, user_id: &str, event: &str, data: &Value) {
        self.to_room(&user_room(user_id), event, data);
    }

    pub fn socket(&self, sid: Sid) -> Option<SocketRef> {
        self.io.get_socket(sid).filter(|s| s.connected())
    }

    /// Runs a write that nobody waits for.
    pub fn write(
        self: &Arc<Self>,
        what: &'static str,
        work: impl Future<Output = Result<(), site_api::fail::Fail>> + Send + 'static,
    ) {
        self.writing.fetch_add(1, Ordering::Relaxed);
        let hub = self.clone();
        tokio::spawn(async move {
            if let Err(error) = work.await {
                log::warn("persist_failed", json!({ "op": what, "error": format!("{error:?}") }));
            }
            hub.writing.fetch_sub(1, Ordering::Relaxed);
        });
    }

    /// At most once in the cache's time, a socket's event has its session read again, behind it.
    fn recheck(self: &Arc<Self>, socket: &SocketRef, session: &Session) {
        // A session is read again, or else the link a Discord token signed in through.
        let token = session.token.clone();
        let linked = session.discord.clone().filter(|d| d.user_id.is_some());
        if token.is_none() && linked.is_none() {
            return;
        }
        if now() as i64 - session.checked.load(Ordering::Relaxed) < CACHE_MS
            || session.checking.swap(true, Ordering::Relaxed)
        {
            return;
        }
        let (hub, session, socket) = (self.clone(), session.clone(), socket.clone());
        tokio::spawn(async move {
            let gone = match (&token, &linked) {
                (Some(token), _) => matches!(hub.sessions.member(token).await, Found::Gone),
                (None, Some(d)) => {
                    !hub.discord.still_linked(&d.discord_id, d.user_id.as_deref().unwrap_or_default()).await
                }
                (None, None) => false,
            };
            if gone {
                let user = session.member.as_ref().map(|m| m.id.clone());
                log::warn("session_revoked_disconnect", json!({ "userId": user, "socketId": socket.id.to_string() }));
                socket.close_connection();
            }
            session.checked.store(now() as i64, Ordering::Relaxed);
            session.checking.store(false, Ordering::Relaxed);
        });
    }

    /// A ban or a revoked session reaches a socket that says nothing, as `watchSocketSession` does in Node.
    async fn sweep_sessions(self: Arc<Self>) {
        let mut tick = tokio::time::interval(Duration::from_millis(CACHE_MS as u64 / 4));
        loop {
            tick.tick().await;
            for socket in self.io.sockets() {
                if let Some(session) = socket.extensions.get::<Session>() {
                    self.recheck(&socket, &session);
                }
            }
        }
    }

    /// The handshake: the page's protocol first, with no database, then who they are.
    async fn admit(&self, socket: &SocketRef, auth: Value) -> Result<(), &'static str> {
        if let Some(received) = auth::outdated(&auth, self.strict) {
            let told = json!({ "expected": auth::PROTOCOL_VERSION, "received": received });
            let _ = socket.emit("protocol:outdated", &told);
            log::warn("protocol_outdated", told);
            return Err("protocol-outdated");
        }
        let token = auth.get("token").and_then(Value::as_str).filter(|t| !t.is_empty());
        let (mut member, known) = match token {
            Some(token) => match self.sessions.member(token).await {
                Found::Member(member) => (Some(member), true),
                Found::Gone => (None, true),
                Found::Unknown => (None, false),
            },
            None => (None, true),
        };
        let signed = token.filter(|_| member.is_some()).map(str::to_owned);
        // A Discord Activity's token is tried only when there is no usable session.
        let mut discord = None;
        if member.is_none()
            && known
            && let Some(token) = auth.get("discordToken").and_then(Value::as_str).filter(|t| !t.is_empty())
        {
            let headers = &socket.req_parts().headers;
            let address = discord::address(|name| headers.get(name)?.to_str().ok().map(str::to_owned));
            if let Some(identity) = self.discord.sign_in(&address, token).await {
                member = identity.user_id.clone().map(|id| Member {
                    id,
                    name: identity.name.clone(),
                    image: Some(identity.avatar.clone()),
                });
                discord = Some(Arc::new(identity));
            }
        }
        socket.extensions.insert(Session {
            token: signed,
            member,
            discord,
            checked: Arc::new(AtomicI64::new(now() as i64)),
            checking: Arc::default(),
        });
        Ok(())
    }

    fn accept(self: &Arc<Self>, socket: SocketRef) {
        let Some(session) = socket.extensions.get::<Session>() else {
            socket.close_connection();
            return;
        };
        let who = Who {
            socket: socket.clone(),
            member: session.member.clone(),
            discord: session.discord.clone(),
            bare: false,
            answer: None,
        };
        log::info("connection", json!({ "userId": who.user_id(), "socketId": socket.id.to_string() }));
        // A call reaches a person, not a tab.
        if !who.user_id().is_empty() {
            socket.join(user_room(who.user_id()));
        }

        let (hub, heard) = (self.clone(), who.clone());
        socket.on_fallback(
            async move |socket: SocketRef, Event(event): Event, TryData(data): TryData<Value>, ack: AckSender| {
                hub.recheck(&socket, &session);
                let answer = Some(Arc::new(Mutex::new(Some(ack))));
                let who = Who { bare: data.is_err(), answer, ..heard };
                hub.event(who, &event, data.unwrap_or(Value::Null)).await;
            },
        );
        let hub = self.clone();
        socket.on_disconnect(async move |socket: SocketRef| {
            socket.leave_all();
            log::info("disconnect", json!({ "userId": who.user_id(), "socketId": socket.id.to_string() }));
            hub.spaces_left(&who);
            hub.call_disconnect(&who);
            hub.group_disconnect(&who);
            crate::games::disconnect(&hub, &who);
            hub.world().limits.forget(who.sid());
        });
    }

    pub fn allowed(&self, who: &Who, event: &str) -> bool {
        self.world().limits.check(who.sid(), event, now())
    }

    async fn event(self: &Arc<Self>, who: Who, event: &str, data: Value) {
        match event.split_once(':').map(|(family, _)| family) {
            Some("call") => self.call_event(who, event, data).await,
            Some("gcall") => self.group_event(who, event, data).await,
            Some("space" | "safety") => self.space_event(who, event, data).await,
            Some(family) => crate::games::event(self, who, family, event, data).await,
            None => {}
        }
    }
}

#[derive(Clone)]
struct Web(Arc<Hub>);

async fn health(State(web): State<Web>) -> impl IntoResponse {
    let body = json!({ "status": "ok", "uptime": web.0.started.elapsed().as_secs_f64() });
    ([(header::CONTENT_TYPE, "application/json")], body.to_string())
}

/// The Node hub, when it holds the parties and the queues, asks for a room for one in a game served here.
async fn party_room(State(web): State<Web>, headers: HeaderMap, body: axum::Json<Value>) -> impl IntoResponse {
    if !web.0.is_node(&headers) {
        return (StatusCode::FORBIDDEN, String::new());
    }
    let size = body["size"].as_u64().unwrap_or(0) as usize;
    let leader = body["leader"].as_str().map(str::to_owned);
    match crate::games::party::local_room(&web.0, body["game"].as_str().unwrap_or_default(), size, leader) {
        Some(code) => (StatusCode::OK, json!({ "roomId": code }).to_string()),
        None => (StatusCode::SERVICE_UNAVAILABLE, String::new()),
    }
}

/// The Node hub says that somebody is no longer in a party.
async fn party_removed(State(web): State<Web>, headers: HeaderMap, body: axum::Json<Value>) -> StatusCode {
    if !web.0.is_node(&headers) {
        return StatusCode::FORBIDDEN;
    }
    let (Some(party), Some(user)) = (body["partyId"].as_str(), body["userId"].as_str()) else {
        return StatusCode::BAD_REQUEST;
    };
    web.0.party_left(party, user);
    StatusCode::NO_CONTENT
}

/// Whether two texts are the same, in a time that does not say where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

fn cors(origins: &str) -> CorsLayer {
    let list: Vec<HeaderValue> = origins.split(',').filter_map(|o| o.trim().parse().ok()).collect();
    CorsLayer::new().allow_methods([Method::GET, Method::POST]).allow_origin(list).allow_credentials(true)
}

/// Serves on `listener` until `stop`.
pub async fn serve(
    config: Config,
    listener: tokio::net::TcpListener,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<(), String> {
    let booted = At::now();
    let db = Db::open(&config.database_url, "SERVER_DB_POOL_SIZE").map_err(|why| format!("DATABASE_URL {why}"))?;
    tokio::spawn(db.clone().tidy());
    let path: &'static str = config.path.trim_end_matches('/').to_owned().leak();
    let (layer, io) = SocketIo::builder()
        .req_path(path)
        .ping_interval(Duration::from_millis(config.ping_interval_ms))
        .ping_timeout(Duration::from_millis(config.ping_timeout_ms))
        .max_payload(config.max_payload)
        // Node queues without end. A room of eight sends a burst of candidates to one socket.
        .max_buffer_size(4096)
        .build_layer();
    let hub = Arc::new(Hub {
        io: io.clone(),
        store: Store(db.clone()),
        db: db.clone(),
        discord: Discord::new(
            &config.discord_app_id,
            &config.discord_bot_token,
            config.redis_url.as_deref(),
            Store(db.clone()),
        ),
        sessions: Sessions::new(Store(db)),
        outside: Outside::new(&config),
        world: Mutex::default(),
        writing: AtomicUsize::new(0),
        strict: config.strict_protocol,
        started: Instant::now(),
    });

    let (admitting, accepting) = (hub.clone(), hub.clone());
    let admit = async move |socket: SocketRef, TryData(auth): TryData<Value>| {
        admitting.admit(&socket, auth.unwrap_or(Value::Null)).await
    };
    let accept = async move |socket: SocketRef| accepting.accept(socket);
    io.ns("/", accept.with(admit));

    let app = axum::Router::new()
        .route("/health", get(health))
        .route("/internal/party-removed", post(party_removed))
        .route("/internal/party-room", post(party_room))
        .with_state(Web(hub.clone()))
        .layer(layer)
        .layer(cors(&config.cors_origin));

    // Group-call rows that a process which died left open. History only, so a failure stops nothing.
    let orphans = hub.clone();
    tokio::spawn(async move {
        match orphans.store.close_orphans(booted).await {
            Ok(0) => {}
            Ok(count) => log::info("group_call_orphans_reconciled", json!({ "count": count })),
            Err(error) => {
                log::warn("group_call_orphan_reconciliation_failed", json!({ "error": format!("{error:?}") }));
            }
        }
    });
    tokio::spawn(hub.clone().sweep_sessions());
    tokio::spawn(hub.clone().sweep_communities());
    tokio::spawn(hub.clone().sweep_parties());

    log::info("server_started", json!({ "port": config.port, "socketPath": config.path }));
    let (stopping, mut stopped) = tokio::sync::watch::channel(false);
    let server = tokio::spawn(async move {
        // As Node's sockets are: else a small message can wait some 40 ms for the one before it to be acknowledged.
        let listener = listener.tap_io(|stream| {
            let _ = stream.set_nodelay(true);
        });
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = stopped.wait_for(|stopped| *stopped).await;
            })
            .await
    });
    stop.await;
    log::info("shutdown_initiated", json!({}));
    let _ = stopping.send(true);
    // Every socket goes: calls end and are written down, seats in rooms are left to the next start's sweep.
    io.close().await;
    let until = Instant::now() + Duration::from_secs(6);
    tokio::task::yield_now().await;
    while hub.writing.load(Ordering::Relaxed) > 0 && Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    server.abort();
    Ok(())
}
