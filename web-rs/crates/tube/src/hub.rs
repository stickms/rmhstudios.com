//! `server/rmhtube/index.ts` and `auth.ts`: the one state, who connects to it, which event goes where, the timers, and
//! the way down.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;

use crate::chat::{self, ChatJob, Restrictions};
use crate::config::Config;
use crate::db::Db;
use crate::pure::{limit, slow};
use crate::rooms::{Room, refuse};
use crate::schema::{self, Command};
use crate::sio::{self, Conn, Io, User};
use crate::stats::{self, Stats};
use crate::store::{self, ChatRow, Write};
use crate::{auth, js, log, metrics, party, redis_bus, server};

const RECHECK_MS: i64 = 60_000;

pub struct App {
    pub cfg: Config,
    pub db: Db,
    hub: Mutex<Hub>,
    pub sessions: Mutex<auth::Cache>,
    /// The Engine.IO sessions that are open.
    pub conns: Mutex<HashMap<String, Arc<Conn>>>,
    writes: mpsc::UnboundedSender<Write>,
    chats: mpsc::UnboundedSender<ChatJob>,
    /// One flush of the statistics at a time.
    pub stats_flush: tokio::sync::Mutex<()>,
    pub started: Instant,
    pub metrics: metrics::Counters,
}

#[derive(Default)]
pub struct Hub {
    pub io: Io,
    pub rooms: IndexMap<String, Room>,
    /// Member to room.
    pub user_room: HashMap<String, String>,
    pub grace: HashMap<String, AbortHandle>,
    pub failover: HashMap<String, AbortHandle>,
    pub empty: HashMap<String, AbortHandle>,
    pub limiter: limit::Limiter,
    pub guard: limit::Guard,
    pub slow: slow::Rooms,
    /// When accounts were made, for raid protection.
    pub ages: HashMap<String, i64>,
    pub restrictions: Restrictions,
    pub stats: Stats,
    /// Taps by bucket and link, not yet written.
    pub heat: IndexMap<(i64, String), i64>,
    pub shutting_down: bool,
    pub serial: u64,
    last_recheck_failure: i64,
    /// Clients that sent no protocol version, and since when they are counted.
    absent: (u64, i64),
}

impl App {
    pub fn lock(&self) -> MutexGuard<'_, Hub> {
        // A handler that panicked has said so; the hub goes on.
        self.hub.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn session(&self) -> MutexGuard<'_, auth::Cache> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setTimeout`, run with the state held. Aborting it is `clearTimeout`: the process has one thread, so a timer
    /// that has not run cannot be running.
    pub fn after(
        self: &Arc<Self>,
        wait: Duration,
        run: impl FnOnce(&Arc<App>, &mut Hub) + Send + 'static,
    ) -> AbortHandle {
        let app = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            run(&app, &mut app.lock());
        })
        .abort_handle()
    }

    fn every(self: &Arc<Self>, period: Duration, run: impl Fn(&Arc<App>) + Send + 'static) {
        let app = self.clone();
        tokio::spawn(async move {
            let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
            ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                ticks.tick().await;
                run(&app);
            }
        });
    }

    pub fn write(&self, write: Write) {
        // The writer is gone only when the process is.
        let _ = self.writes.send(write);
    }

    pub fn chat_write(&self, row: ChatRow) {
        let _ = self.chats.send(ChatJob::Row(row));
    }

    /// Waits for every write asked for so far.
    pub async fn written(&self) {
        let (done, wait) = oneshot::channel();
        self.write(Write::Barrier(done));
        let _ = wait.await;
    }

    async fn chat_flushed(&self) {
        let (done, wait) = oneshot::channel();
        let _ = self.chats.send(ChatJob::Flush(done));
        let _ = wait.await;
    }

    /// Reads a room that is not in memory. It is not there afterwards if it is gone, closed or removed.
    pub async fn load_room(&self, id: &str) -> Result<(), crate::db::Error> {
        if self.lock().rooms.contains_key(id) {
            return Ok(());
        }
        // A room this hub has just closed is closed in the database too.
        self.written().await;
        let loaded = store::load_rooms(&self.db, Some(id)).await?;
        let mut hub = self.lock();
        for room in loaded {
            // Another join may have brought it while this one read: that one has its bans and its password.
            if !hub.rooms.contains_key(&room.id) {
                log::info("room_loaded_from_db", json!({ "roomId": room.id }));
                hub.adopt(room);
            }
        }
        Ok(())
    }

    async fn restore_rooms(&self) -> Result<(), crate::db::Error> {
        let loaded = store::load_rooms(&self.db, None).await?;
        let mut hub = self.lock();
        let mut restored = 0;
        for room in loaded {
            if !hub.rooms.contains_key(&room.id) && !room.members.is_empty() {
                hub.adopt(room);
                restored += 1;
            }
        }
        if restored > 0 {
            log::info("rooms_restored_from_db", json!({ "count": restored }));
        }
        Ok(())
    }

    /// The web tier edits a watch party's name and time with no word to the hub. A failure keeps the old ones.
    pub async fn refresh_scheduled(&self, ids: Vec<String>) {
        match store::scheduled(&self.db, &ids).await {
            Ok(rows) => {
                let mut hub = self.lock();
                for (id, name, when) in rows {
                    if let Some(room) = hub.rooms.get_mut(&id) {
                        room.name = name;
                        room.scheduled_for = when;
                    }
                }
            }
            Err(error) => log::warn("party_refresh_failed", json!({ "err": error.to_string() })),
        }
    }

    /// A message of the web tier.
    pub fn heard(self: &Arc<Self>, channel: &str, data: &Value) {
        let field = |key: &str, most: usize| {
            data.get(key).and_then(Value::as_str).filter(|v| (1..=most).contains(&schema::length(v)))
        };
        let mut hub = self.lock();
        match channel {
            redis_bus::CHAT_REMOVED => {
                if let (Some(room), Some(message)) = (field("roomId", 64), field("messageId", 64)) {
                    hub.remove_message(room, message);
                }
            }
            redis_bus::ROOM_CLOSED => {
                if let Some(room) = field("roomId", 32) {
                    hub.close_by_moderator(self, room);
                }
            }
            redis_bus::MEMBER_ERASED => {
                if let Some(user) = field("userId", 128) {
                    hub.erase_member_name(user);
                }
            }
            _ => {}
        }
    }

    // ── Sockets ──

    fn connect_error(conn: &Conn, message: &str, data: Option<Value>) {
        let mut body = json!({ "message": message });
        if let (Some(data), Some(body)) = (data, body.as_object_mut()) {
            body.insert("data".to_owned(), data);
        }
        conn.connected.store(false, std::sync::atomic::Ordering::Relaxed);
        conn.send(format!("44{body}"));
    }

    /// A Socket.IO CONNECT: the protocol first, then the session.
    pub fn connect(self: &Arc<Self>, conn: Arc<Conn>, handshake: Option<Value>) {
        let handshake = handshake.unwrap_or(Value::Null);
        let declared = handshake.get("protocol");
        let verdict = auth::check_protocol(declared);
        let expected = auth::PROTOCOL_VERSION;
        if verdict == auth::Verdict::Mismatch || (verdict == auth::Verdict::Absent && self.cfg.protocol_strict) {
            let received = declared.and_then(Value::as_str).unwrap_or("");
            log::warn("protocol_outdated", json!({ "expected": expected, "received": received }));
            let data = json!({ "expected": expected, "received": received });
            // Said twice, as Node says it: an event, and the refusal.
            conn.send(format!("42{}", sio::args("protocol:outdated", &data)));
            Self::connect_error(&conn, "protocol-outdated", Some(data));
            return;
        }
        if verdict == auth::Verdict::Absent {
            let mut hub = self.lock();
            let now = js::now();
            hub.absent.0 += 1;
            if now - hub.absent.1 >= 60_000 {
                log::warn("protocol_absent", json!({ "expected": expected, "count": hub.absent.0 }));
                hub.absent = (0, now);
            }
        }
        let Some(token) = handshake.get("token").and_then(Value::as_str).filter(|t| !t.is_empty()) else {
            Self::connect_error(&conn, "AUTH_REQUIRED", None);
            return;
        };
        let cached = self.session().get(token, js::now());
        if let Some(user) = cached {
            self.admit(conn, user, &handshake);
            return;
        }
        let (app, token) = (self.clone(), token.to_owned());
        tokio::spawn(async move {
            let now = js::now();
            match auth::look_up(&app.db, &token, now).await {
                Ok(auth::Lookup::Ok { user, expires_at }) => {
                    app.session().put(&token, user.clone(), expires_at, now);
                    app.admit(conn, user, &handshake);
                }
                Ok(auth::Lookup::Expired) => Self::connect_error(&conn, "SESSION_EXPIRED", None),
                Ok(_) => Self::connect_error(&conn, "AUTH_FAILED", None),
                Err(error) => {
                    log::error("auth_validation_error", json!({ "error": error.to_string() }));
                    Self::connect_error(&conn, "AUTH_FAILED", None);
                }
            }
        });
    }

    fn admit(self: &Arc<Self>, conn: Arc<Conn>, user: User, handshake: &Value) {
        let mut hub = self.lock();
        if conn.is_closing() || hub.shutting_down || hub.io.socket_of(&conn.id).is_some() {
            return;
        }
        let now = js::now();
        let asked = |key: &str| handshake.get(key).and_then(Value::as_str);
        let recovered = match (asked("pid"), asked("offset")) {
            (Some(pid), Some(offset)) => hub.io.recover(pid, offset, &user.id, now),
            _ => None,
        };
        let (sid, pid) = match &recovered {
            Some(r) => (r.sid.clone(), r.pid.clone()),
            None => (sio::socket_id(), sio::socket_id()),
        };
        hub.io.add(sid.clone(), pid.clone(), conn.clone(), user.clone(), now);
        if let Some(recovered) = &recovered {
            // Only the room the member is still in: not one they were put out of while they were away.
            let still = hub.user_room.get(&user.id).filter(|room| recovered.rooms.contains(room)).cloned();
            if let Some(room) = still {
                hub.io.join(&sid, &room);
            }
        }
        // What was missed goes ahead of the answer, as `socket.io` sends it: the client holds it until it is connected.
        // Unlike there, only after the session has been looked at.
        if let Some(recovered) = &recovered {
            hub.io.replay(recovered);
        }
        conn.send(format!("40{}", json!({ "sid": sid, "pid": pid })));
        self.metrics.count("ws.connections");
        log::info("connection", json!({ "userId": user.id, "userName": user.name, "socketId": sid }));
        hub.attempt_reconnect(self, &sid);
    }

    /// The transport is gone. Said once for a connection.
    pub fn connection_lost(self: &Arc<Self>, conn: &Conn, reason: &str) {
        let mut hub = self.lock();
        let Some(sid) = hub.io.socket_of(&conn.id).map(str::to_owned) else { return };
        let recoverable = matches!(reason, "transport close" | "transport error" | "ping timeout" | "forced close");
        hub.drop_socket(self, &sid, recoverable, reason);
    }

    /// An event of a connected socket.
    pub fn event(self: &Arc<Self>, conn: &Conn, name: &str, payload: Option<&Value>) {
        let mut hub = self.lock();
        let Some(sid) = hub.io.socket_of(&conn.id).map(str::to_owned) else { return };
        self.metrics.inbound(name);
        hub.watch_session(self, &sid);
        hub.dispatch(self, &sid, name, payload);
    }
}

impl Hub {
    pub fn adopt(&mut self, mut room: Room) {
        self.serial += 1;
        room.serial = self.serial;
        for user in room.members.keys() {
            self.user_room.insert(user.clone(), room.id.clone());
        }
        self.rooms.insert(room.id.clone(), room);
    }

    /// Takes a socket out and tells the rooms.
    fn drop_socket(&mut self, app: &Arc<App>, sid: &str, recoverable: bool, reason: &str) {
        let Some(socket) = self.io.remove(sid, recoverable, js::now()) else { return };
        app.metrics.count("ws.disconnects");
        let user = socket.user;
        log::info("disconnect", json!({ "userId": user.id, "userName": user.name, "socketId": sid, "reason": reason }));
        self.member_dropped(app, sid, &user.id);
        self.limiter.forget(sid);
        self.guard.forget(sid);
    }

    /// `socket.disconnect(true)`.
    pub fn disconnect(&mut self, app: &Arc<App>, sid: &str) {
        let Some(conn) = self.io.sockets.get(sid).map(|socket| socket.conn.clone()) else { return };
        conn.send("41".to_owned());
        conn.close();
        self.drop_socket(app, sid, false, "server namespace disconnect");
    }

    /// A ban or a revoked session reaches an open socket: looked at again at most once a minute, on its own events.
    fn watch_session(&mut self, app: &Arc<App>, sid: &str) {
        let now = js::now();
        let Some(socket) = self.io.sockets.get_mut(sid) else { return };
        if socket.checking || now - socket.checked_at < RECHECK_MS {
            return;
        }
        socket.checking = true;
        let (app, sid, token) = (app.clone(), sid.to_owned(), socket.user.token.clone());
        tokio::spawn(async move {
            let cached = app.session().get(&token, js::now());
            let found = match cached {
                Some(_) => Ok(None),
                None => auth::look_up(&app.db, &token, js::now()).await.map(Some),
            };
            let mut hub = app.lock();
            let revoked = match found {
                Ok(Some(auth::Lookup::Ok { user, expires_at })) => {
                    app.session().put(&token, user, expires_at, js::now());
                    None
                }
                Ok(Some(auth::Lookup::NotFound)) => Some("not_found"),
                Ok(Some(auth::Lookup::Expired)) => Some("expired"),
                Ok(Some(auth::Lookup::Banned)) => Some("banned"),
                Ok(None) => None,
                Err(error) => {
                    if js::now() - hub.last_recheck_failure >= 60_000 {
                        hub.last_recheck_failure = js::now();
                        log::warn("session_recheck_failed", json!({ "error": error.to_string() }));
                    }
                    None
                }
            };
            if let Some(socket) = hub.io.sockets.get_mut(&sid) {
                socket.checked_at = js::now();
                socket.checking = false;
                if let Some(status) = revoked {
                    let user = socket.user.id.clone();
                    log::warn("session_revoked_disconnect", json!({ "userId": user, "status": status }));
                    hub.disconnect(&app, &sid);
                }
            }
        });
    }

    /// Limit, then schema, then handler.
    fn dispatch(&mut self, app: &Arc<App>, sid: &str, name: &str, payload: Option<&Value>) {
        // The rewind tap hears every seek, before it is applied and whatever its limit says.
        if name == "rmhtube:sync:seek"
            && let Some(Command::Seek(time)) = schema::read(name, payload)
        {
            self.rewind_tap(sid, time);
        }
        if !schema::is_event(name) {
            return;
        }
        if let Some(rule) = limit::rule(name)
            && !self.limiter.check(sid, name, rule, js::now())
        {
            log::warn("rate_limited", json!({ "socketId": sid, "eventName": name }));
            refuse(&mut self.io, sid, "RATE_LIMITED", &format!("Too many {name} requests. Please slow down."));
            return;
        }
        let Some(command) = schema::read(name, payload) else {
            log::warn("invalid_payload", json!({ "socketId": sid, "eventName": name }));
            refuse(&mut self.io, sid, "INVALID_PAYLOAD", "Invalid payload.");
            return;
        };
        use Command as C;
        match command {
            C::Create { settings, name } => self.create_room(app, sid, settings, name),
            C::Join { room_id, password } => self.join_room(app, sid, room_id, password),
            C::Leave => self.leave_room(app, sid),
            C::Kick(target) => self.kick(app, sid, &target),
            C::TransferHost(target) => self.transfer_host(app, sid, &target),
            C::UpdateSettings(patch) => self.update_settings(app, sid, patch),
            C::Browse { limit } => self.browse(app, sid, limit),
            C::SetLeader(target) => self.set_leader(sid, &target),
            C::Ban { target, reason } => self.ban(app, sid, &target, reason),
            C::Unban(target) => self.unban(sid, &target),
            C::Invite { expires_in, max_uses } => self.create_invite(sid, &expires_in, max_uses),
            C::SetStatus(status) => self.set_status(sid, status),
            C::CheckHistory(ids) => self.check_history(sid, &ids),
            C::RequestControl => self.request_control(sid),
            C::PartySync => self.party_sync(sid),
            C::PredictOpen(question) => self.predict_open(sid, question),
            C::PredictPick { choice, points } => self.predict_pick(sid, choice, points),
            C::PredictResolve(outcome) => self.predict_resolve(sid, outcome),
            C::BingoStart(pool) => self.bingo_start(sid, &pool),
            C::BingoCall(square) => self.bingo_call(sid, square),
            C::BingoClaim => self.bingo_claim(sid),
            C::BingoEnd => self.bingo_end(sid),
            C::HostState { playing, current_time, rate, timestamp, stalled, live } => {
                self.host_state(sid, playing, current_time, rate, timestamp, stalled, live);
            }
            C::Play(time) => self.play(sid, time),
            C::Pause(time) => self.pause(sid, time),
            C::Seek(time) => self.seek(sid, time),
            C::SetSpeed(speed) => self.set_speed(sid, speed),
            C::Ping(time) => self.ping(sid, time),
            C::SyncRequest => self.sync_request(sid),
            C::Stall(stalled) => self.stall(sid, stalled),
            C::QueueAdd { url, title } => self.queue_add(app, sid, url, title),
            C::AddPlaylist(id) => self.add_playlist(app, sid, id),
            C::QueueRemove(item) => self.queue_remove(app, sid, &item),
            C::Reorder { item, position } => self.reorder(app, sid, &item, position),
            C::PlayItem(item) => self.play_item(sid, &item),
            C::Skip(item) => self.skip(app, sid, item.as_deref()),
            C::VoteSkip => self.vote_skip(app, sid),
            C::Meta { item, duration, live, title } => self.queue_meta(app, sid, &item, duration, live, title),
            C::Reaction(emoji) => self.reaction(app, sid, &emoji),
            C::Vote(item) => self.vote(app, sid, &item),
            C::Shuffle => self.shuffle(app, sid),
            C::SubtitleAdd { item, label, lang, cues } => self.subtitle_add(app, sid, &item, &label, lang, cues),
            C::SubtitleRemove(id) => self.subtitle_remove(app, sid, id),
            C::Chat { content, reply_to, mentions, timestamp } => {
                self.chat(app, sid, content, reply_to, mentions, timestamp);
            }
            C::SlowMode(seconds) => self.slow_mode_set(sid, seconds),
            C::Typing => self.typing(sid),
            C::ChatReact { message, emoji } => self.chat_react(app, sid, &message, &emoji),
            C::Pin(message) => self.chat_pin(sid, message),
        }
    }
}

fn start_timers(app: &Arc<App>) {
    let ms = Duration::from_millis;
    app.every(ms(app.cfg.heartbeat_ms), |app| app.lock().heartbeat(app));
    app.every(ms(app.cfg.gc_interval_ms), |app| app.lock().collect(app));
    app.lock().stats.starting();
    app.every(ms(5_000), |app| app.lock().sample(app));
    app.every(ms(60_000), |app| {
        let app = app.clone();
        tokio::spawn(async move {
            if let Ok(_one) = app.stats_flush.try_lock() {
                stats::flush_held(&app).await;
            }
        });
    });
    app.every(ms(20_000), |app| {
        let app = app.clone();
        tokio::spawn(async move { party::flush_heat(&app).await });
    });
    app.every(ms(10_000), |app| {
        let now = js::now();
        app.session().sweep(now);
        app.db.tidy();
        let mut hub = app.lock();
        hub.limiter.sweep(now);
        hub.guard.sweep(now);
        hub.restrictions.sweep(now);
        hub.io.sweep(now);
    });
}

async fn bounded(work: impl Future<Output = ()>, most: Duration) {
    let _ = tokio::time::timeout(most, work).await;
}

/// Flushes what is held before the process ends: heat, chat, statistics and the writes on their way.
async fn shut_down(app: &Arc<App>) {
    let conns: Vec<Arc<Conn>> = {
        // No grace timers and no leave rows: nobody has walked out.
        app.lock().shutting_down = true;
        app.conns.lock().unwrap_or_else(PoisonError::into_inner).values().cloned().collect()
    };
    for conn in conns {
        conn.close();
    }
    let bound = Duration::from_millis((app.cfg.shutdown_timeout_ms / 2).max(1_000));
    tokio::join!(
        bounded(party::flush_heat(app), bound),
        bounded(app.chat_flushed(), bound),
        bounded(
            async {
                let _one = app.stats_flush.lock().await;
                stats::flush_held(app).await;
            },
            bound
        ),
        bounded(app.written(), bound),
    );
    // For what a read that was still out has added since.
    bounded(app.chat_flushed(), bound).await;
    log::info("db_client_disconnected", json!({}));
}

async fn serve(cfg: Config) -> Result<(), String> {
    let db = Db::open(&cfg.database_url, cfg.pool_size).map_err(|why| format!("DATABASE_URL {why}"))?;
    let redis = match &cfg.redis_url {
        // Without the three channels a moderator's removals would not reach running rooms.
        Some(url) if url.starts_with("rediss:") => return Err("REDIS_URL asks for TLS, and Rust has none".to_owned()),
        Some(url) => Some(redis::Client::open(url.as_str()).map_err(|_| "REDIS_URL is not an address")?),
        None => None,
    };
    let (writes, mut waiting) = mpsc::unbounded_channel();
    let (chats, lines) = mpsc::unbounded_channel();
    let io = Io::keeping(cfg.grace_ms as i64);
    let app = Arc::new(App {
        cfg,
        db,
        hub: Mutex::new(Hub { io, absent: (0, 0), ..Hub::default() }),
        sessions: Mutex::default(),
        conns: Mutex::default(),
        writes,
        chats,
        stats_flush: tokio::sync::Mutex::new(()),
        started: Instant::now(),
        metrics: metrics::Counters::default(),
    });
    let database = app.db.clone();
    tokio::spawn(async move {
        while let Some(write) = waiting.recv().await {
            store::apply(&database, write).await;
        }
    });
    tokio::spawn(chat::writer(app.clone(), lines));
    if let Some(client) = redis {
        tokio::spawn(redis_bus::listen(app.clone(), client));
    }
    if let Err(error) = app.restore_rooms().await {
        // Start anyway: rooms are loaded when somebody joins them.
        log::error("db_restore_failed", json!({ "error": error.to_string() }));
    }

    let listener = server::bind(app.cfg.port).await.map_err(|e| format!("cannot listen: {e}"))?;
    start_timers(&app);
    log::info("server_started", json!({ "port": app.cfg.port, "socketPath": app.cfg.socket_path }));

    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate()).map_err(|e| e.to_string())?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|e| e.to_string())?;
    let name = tokio::select! {
        () = server::accept(app.clone(), listener) => return Err("the listener stopped".to_owned()),
        _ = terminate.recv() => "SIGTERM",
        _ = interrupt.recv() => "SIGINT",
    };
    log::info("shutdown_initiated", json!({ "signal": name }));
    let limit = Duration::from_millis(app.cfg.shutdown_timeout_ms);
    if tokio::time::timeout(limit, shut_down(&app)).await.is_err() {
        return Err("forced shutdown: timeout".to_owned());
    }
    Ok(())
}

/// Reads the environment and runs until told to stop. The exit code.
pub fn run() -> i32 {
    let cfg = Config::read();
    let refusal = if cfg.cors_origin.is_empty() {
        Some("CORS_ORIGIN must be set (RMHTUBE_CORS_ORIGIN or SOCKET_CORS_ORIGIN)")
    } else if cfg.database_url.is_empty() {
        Some("DATABASE_URL not set")
    } else if std::env::var("REALTIME_REDIS_ADAPTER").is_ok_and(|v| v == "1") {
        Some("REALTIME_REDIS_ADAPTER is set and the Rust hub has no Redis adapter: keep Node's")
    } else {
        None
    };
    if let Some(message) = refusal {
        log::error("fatal_config", json!({ "message": message }));
        return 1;
    }
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            log::error("fatal_runtime", json!({ "error": error.to_string() }));
            return 1;
        }
    };
    match runtime.block_on(serve(cfg)) {
        Ok(()) => 0,
        Err(message) => {
            log::error("fatal", json!({ "message": message }));
            1
        }
    }
}
