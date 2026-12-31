//! The session's browser wiring (`mp/index.ts`, `hub-client.ts`): the mailbox over the engine's files, the hub over
//! `live`'s socket, IndexedDB, localStorage, WebRTC and the platform's CSPRNG, behind the page's [`Link`].

// Callbacks are spelled out where they are taken.
#![allow(clippy::type_complexity)]

use std::cell::{Cell, RefCell};
use std::pin::Pin;
use std::rc::{Rc, Weak};

use js_sys::{Array, Function, Promise, Uint8Array};
use live::socket::{Heard, Socket};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;

use super::fs::Fs;
use super::js::{self, call, get, object};
use super::mp::{Link, PackStatus, Seen};
use super::packs::{load_pack, unpack};
use super::runtime::{MpHost, mount_optional_files};
use crate::engine::entry::{Handover, HubState, MpIntent};
use crate::engine::pack::{self, optional_pack_marker};
use crate::mp::bridge::{Mailbox, MailboxFs, MailboxHooks, MailboxOptions, OnDelete, OnMove};
use crate::mp::bridge_protocol::{self, J2L, L2J, LogLevel};
use crate::mp::history::KeyValue;
use crate::mp::invites::{Inviter, active_inviter, subscribe_active_inviter};
use crate::mp::lobby::context::{BlockedIds, RuntimeDeps};
use crate::mp::lobby::runtime::{MpRuntime, RuntimeOptions, StartIntent};
use crate::mp::optional_packs::{Loaded, OptionalPacks, PackSource};
use crate::mp::rejoin::rejoin_store::{RejoinSnapshot, SNAPSHOT_DB, SNAPSHOT_KEEP, SNAPSHOT_STORE, SnapshotStore};
use crate::mp::rng::{crypto_seed, crypto_seed_string};
use crate::mp::seams::{BridgeLike, Cancel, FsLike, HubAccount, HubLike, HubStatus, OnS2c, OnStatus, Scheduler};
use crate::mp::session::{content_hash, parse_blocked, random_id};
use crate::mp::types::{OptionalPack, name_of};
use crate::mp::value::Value;
use crate::net::events::{C2S, parse_relay, parse_s2c};
#[cfg(not(feature = "mp-test"))]
use crate::p2p::P2pTestHooks;
use crate::p2p::{real_scheduler, webrtc_connector};

fn warn(line: &str) {
    js::warn(line);
}

/* ─── The engine's files ─────────────────────────────────────────────────── */

struct EngineFs(Fs);

impl MailboxFs for EngineFs {
    fn read_file(&self, path: &str) -> Option<Vec<u8>> {
        self.0.read(path).ok().map(|b| b.to_vec())
    }
    fn write_file(&self, path: &str, data: &str) -> bool {
        self.0.write_text(path, data).is_ok()
    }
    fn unlink(&self, path: &str) -> bool {
        self.0.unlink(path).is_ok()
    }
    fn exists(&self, path: &str) -> bool {
        self.0.exists(path)
    }
}

impl FsLike for EngineFs {
    fn read_file(&self, path: &str) -> Option<Vec<u8>> {
        MailboxFs::read_file(self, path)
    }
    fn write_file(&self, path: &str, data: &[u8]) -> bool {
        self.0.write_bytes(path, data).is_ok()
    }
    fn exists(&self, path: &str) -> bool {
        self.0.exists(path)
    }
    fn mkdir(&self, path: &str) -> bool {
        self.0.mkdir(path).is_ok()
    }
}

struct Tracking(Rc<MpHost>);

impl MailboxHooks for Tracking {
    fn tracking(&self) -> bool {
        self.0.tracking
    }
    fn on_move(&self, f: OnMove) -> Cancel {
        self.0.on_move(move |from, to| f(from, to))
    }
    fn on_delete(&self, f: OnDelete) -> Cancel {
        self.0.on_delete(move |path| f(path))
    }
}

/* ─── localStorage ───────────────────────────────────────────────────────── */

struct LocalStorage(JsValue);

impl LocalStorage {
    /// None when the page cannot use it.
    fn open() -> Option<Self> {
        Some(js::path(&["localStorage"])).filter(JsValue::is_object).map(Self)
    }
}

impl KeyValue for LocalStorage {
    fn get_item(&self, key: &str) -> Option<String> {
        call(&self.0, "getItem", &[&key.into()]).ok()?.as_string()
    }
    fn set_item(&self, key: &str, value: &str) {
        let _ = call(&self.0, "setItem", &[&key.into(), &value.into()]);
    }
    fn remove_item(&self, key: &str) {
        let _ = call(&self.0, "removeItem", &[&key.into()]);
    }
}

/* ─── IndexedDB snapshots ────────────────────────────────────────────────── */

/// A request of IndexedDB as a promise of its result.
fn request(request: &JsValue) -> Promise {
    let request = request.clone();
    Promise::new(&mut |done: Function, failed: Function| {
        let of = request.clone();
        js::set(&request, "onsuccess", &js::func1(move |_| drop(done.call1(&JsValue::NULL, &get(&of, "result")))));
        js::set(&request, "onerror", &js::func1(move |_| drop(failed.call0(&JsValue::NULL))));
    })
}

async fn answer(asked: JsValue) -> Result<JsValue, JsValue> {
    js::wait(request(&asked).into()).await
}

#[derive(Default)]
struct IdbSnapshots(RefCell<Option<JsValue>>);

async fn database(of: Rc<IdbSnapshots>) -> Result<JsValue, JsValue> {
    if let Some(db) = of.0.borrow().clone() {
        return Ok(db);
    }
    let asked = call(&js::path(&["indexedDB"]), "open", &[&SNAPSHOT_DB.into(), &1.into()])?;
    let upgrade = asked.clone();
    js::set(
        &asked,
        "onupgradeneeded",
        &js::func1(move |_| {
            let db = get(&upgrade, "result");
            let names = get(&db, "objectStoreNames");
            if !call(&names, "contains", &[&SNAPSHOT_STORE.into()]).is_ok_and(|v| v.is_truthy()) {
                let options = object(&[("keyPath", "runId".into())]);
                let _ = call(&db, "createObjectStore", &[&SNAPSHOT_STORE.into(), &options]);
            }
        }),
    );
    let db = answer(asked).await?;
    of.0.replace(Some(db.clone()));
    Ok(db)
}

async fn store(of: Rc<IdbSnapshots>, mode: &str) -> Result<JsValue, JsValue> {
    let db = database(of).await?;
    let tx = call(&db, "transaction", &[&SNAPSHOT_STORE.into(), &mode.into()])?;
    call(&tx, "objectStore", &[&SNAPSHOT_STORE.into()])
}

fn snapshot_of(v: &JsValue) -> Option<RejoinSnapshot> {
    if !v.is_object() {
        return None;
    }
    let run = get(v, "run").dyn_into::<Uint8Array>().ok()?;
    Some(RejoinSnapshot {
        run_id: get(v, "runId").as_string()?,
        code: get(v, "code").as_string()?,
        saved_at: get(v, "savedAt").as_f64().unwrap_or(0.0),
        run: run.to_vec(),
        state: get(v, "state").as_string()?,
    })
}

async fn put_snapshot(of: Rc<IdbSnapshots>, snap: RejoinSnapshot) -> Result<(), JsValue> {
    let value = object(&[
        ("runId", snap.run_id.as_str().into()),
        ("code", snap.code.as_str().into()),
        ("savedAt", snap.saved_at.into()),
        ("run", Uint8Array::from(snap.run.as_slice()).into()),
        ("state", snap.state.as_str().into()),
    ]);
    let writing = store(of.clone(), "readwrite").await?;
    answer(call(&writing, "put", &[&value])?).await?;
    let reading = store(of.clone(), "readonly").await?;
    let all: Array = answer(call(&reading, "getAll", &[])?).await?.dyn_into()?;
    let mut all: Vec<(f64, String)> =
        all.iter().filter_map(|v| snapshot_of(&v)).map(|s| (s.saved_at, s.run_id)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let deleting = store(of, "readwrite").await?;
    // All asked before the first wait, so the transaction stays open.
    let asked: Vec<Promise> = all
        .iter()
        .skip(SNAPSHOT_KEEP)
        .filter_map(|s| call(&deleting, "delete", &[&s.1.as_str().into()]).ok())
        .map(|r| request(&r))
        .collect();
    for one in asked {
        js::wait(one.into()).await?;
    }
    Ok(())
}

struct Snapshots(Rc<IdbSnapshots>);

impl SnapshotStore for Snapshots {
    fn put(&self, snap: RejoinSnapshot) {
        let of = self.0.clone();
        // A rejoin without a snapshot starts the run fresh.
        spawn_local(async move { drop(put_snapshot(of, snap).await) });
    }

    fn get(&self, run_id: &str, done: Box<dyn FnOnce(Option<RejoinSnapshot>)>) {
        let (of, run_id) = (self.0.clone(), JsValue::from_str(run_id));
        spawn_local(async move {
            let found = async {
                let reading = store(of, "readonly").await?;
                answer(call(&reading, "get", &[&run_id])?).await
            }
            .await;
            done(found.ok().and_then(|v| snapshot_of(&v)));
        });
    }

    fn delete(&self, run_id: &str) {
        let (of, run_id) = (self.0.clone(), JsValue::from_str(run_id));
        spawn_local(async move {
            if let Ok(writing) = store(of, "readwrite").await {
                drop(call(&writing, "delete", &[&run_id]));
            }
        });
    }
}

/* ─── The site ───────────────────────────────────────────────────────────── */

/// The body of a same-origin GET that answered well.
async fn fetch_text(path: &str) -> Option<String> {
    let options = object(&[("credentials", "same-origin".into())]);
    let asked = call(&js::window(), "fetch", &[&path.into(), &options]).ok()?;
    let res = js::wait(asked).await.ok()?;
    if !get(&res, "ok").is_truthy() {
        return None;
    }
    js::wait(call(&res, "text", &[]).ok()?).await.ok()?.as_string()
}

/// `{session: {token}, user: {id, name, username, image}}`, read anew each time.
async fn site_session() -> Option<Value> {
    Value::parse(&fetch_text("/api/auth/get-session").await?)
}

fn account_of(session: &Value) -> Option<HubAccount> {
    let user = session.get("user")?;
    let text = |k: &str| user.get(k).and_then(Value::as_str).filter(|v| !v.is_empty());
    Some(HubAccount {
        id: text("id")?.to_owned(),
        name: text("username").or_else(|| text("name")).unwrap_or("Player").chars().take(64).collect(),
        avatar_url: user.get("image").and_then(Value::as_str).map(str::to_owned),
    })
}

fn blocked_ids() -> BlockedIds {
    Rc::new(|done| {
        spawn_local(async move {
            done(fetch_text("/api/moderation/block").await.map(|b| parse_blocked(&b)).unwrap_or_default());
        });
    })
}

/* ─── The hub ────────────────────────────────────────────────────────────── */

type Listener = (u32, &'static str, OnS2c);

#[derive(Default)]
struct HubClient {
    me: Weak<HubClient>,
    socket: RefCell<Option<Socket>>,
    listeners: RefCell<Vec<Listener>>,
    status_listeners: RefCell<Vec<(u32, OnStatus)>>,
    ids: Cell<u32>,
    status: Cell<Option<HubStatus>>,
    connected_once: Cell<bool>,
}

/// Where the page was told the games hub is (`hub` of its seed).
fn hub_seed() -> Option<(String, String)> {
    let seed = js::element("#play-seed")?.text_content()?;
    let seed = Value::parse(&seed)?;
    let hub = seed.get("hub")?;
    let text = |k: &str| hub.get(k).and_then(Value::as_str).map(str::to_owned);
    Some((text("url").filter(|u| !u.is_empty())?, text("protocol")?))
}

async fn who() -> String {
    let session = site_session().await;
    let token = session.as_ref().and_then(|s| s.get("session")?.get("token"));
    match token {
        Some(token @ Value::Str(_)) => ["{\"token\":", &token.to_json(), "}"].concat(),
        _ => "{}".to_owned(),
    }
}

impl HubClient {
    fn open() -> Rc<Self> {
        let client = Rc::new_cyclic(|me| Self { me: me.clone(), ..Self::default() });
        let Some((url, protocol)) = hub_seed() else {
            warn("[mp hub] this page names no games hub");
            client.status.set(Some(HubStatus::Offline));
            return client;
        };
        client.status.set(Some(HubStatus::Connecting));
        let weak = client.me.clone();
        let auth: live::socket::Auth = Box::new(|| -> Pin<Box<dyn Future<Output = String>>> { Box::pin(who()) });
        let socket = Socket::open(&url, "/socket/", protocol, auth, move |_, heard| {
            let Some(me) = weak.upgrade() else { return };
            match heard {
                Heard::Connected { .. } => {
                    let again = me.connected_once.replace(true);
                    me.status_is(HubStatus::Connected, again);
                }
                Heard::Lost => me.status_is(HubStatus::Connecting, false),
                Heard::Event(name, data) => {
                    let parsed = Value::parse(data).and_then(|v| parse_s2c(name, &v));
                    match parsed {
                        Some(msg) => me.dispatch(name, &msg),
                        None if me.hears(name) => warn(&["[mp hub] dropped malformed ", name].concat()),
                        None => {}
                    }
                }
            }
        });
        let weak = client.me.clone();
        socket.on_binary(move |name, bytes| {
            if name == "balatro:p2p:relay"
                && let (Some(me), Some(msg)) = (weak.upgrade(), parse_relay(bytes))
            {
                me.dispatch(name, &msg);
            }
        });
        client.socket.replace(Some(socket));
        client
    }

    fn status_is(&self, status: HubStatus, reconnect: bool) {
        self.status.set(Some(status));
        let listeners: Vec<OnStatus> = self.status_listeners.borrow().iter().map(|l| l.1.clone()).collect();
        for f in listeners {
            f(status, reconnect, None);
        }
    }

    fn hears(&self, name: &str) -> bool {
        self.listeners.borrow().iter().any(|l| l.1 == name)
    }

    fn dispatch(&self, name: &str, msg: &crate::net::events::S2C) {
        let listeners: Vec<OnS2c> =
            self.listeners.borrow().iter().filter(|l| l.1 == name).map(|l| l.2.clone()).collect();
        for f in listeners {
            f(msg);
        }
    }

    fn next_id(&self) -> u32 {
        self.ids.replace(self.ids.get() + 1)
    }
}

impl HubLike for HubClient {
    fn status(&self) -> HubStatus {
        self.status.get().unwrap_or(HubStatus::Offline)
    }

    fn emit(&self, msg: C2S) {
        let socket = self.socket.borrow().clone();
        let Some(socket) = socket else { return };
        match (&msg, msg.data()) {
            (C2S::Relay(bytes), _) => {
                socket.emit_binary(msg.name(), bytes);
            }
            (_, Some(data)) => {
                socket.emit(msg.name(), &data.to_json());
            }
            _ => {}
        }
    }

    fn on(&self, event: &'static str, f: OnS2c) -> Cancel {
        let id = self.next_id();
        self.listeners.borrow_mut().push((id, event, f));
        let me = self.me.clone();
        Box::new(move || {
            if let Some(me) = me.upgrade() {
                me.listeners.borrow_mut().retain(|l| l.0 != id);
            }
        })
    }

    fn on_status(&self, f: OnStatus) -> Cancel {
        let id = self.next_id();
        self.status_listeners.borrow_mut().push((id, f));
        let me = self.me.clone();
        Box::new(move || {
            if let Some(me) = me.upgrade() {
                me.status_listeners.borrow_mut().retain(|l| l.0 != id);
            }
        })
    }

    fn account(&self, done: Box<dyn FnOnce(Option<HubAccount>)>) {
        spawn_local(async move {
            done(site_session().await.as_ref().and_then(account_of));
        });
    }

    fn destroy(&self) {
        self.listeners.borrow_mut().clear();
        self.status_listeners.borrow_mut().clear();
        if let Some(socket) = self.socket.take() {
            socket.stop();
        }
    }
}

/* ─── Optional packs ─────────────────────────────────────────────────────── */

struct Packs(Fs);

async fn mount(fs: Fs, kind: OptionalPack) -> Result<usize, String> {
    let info = match kind {
        OptionalPack::Release => pack::packs().and_then(|p| p.release),
    };
    let name = "release";
    let info = info.ok_or_else(|| [name, "-pack-missing"].concat())?;
    let failed = |status: u16| ["pack-", &status.to_string()].concat();
    let all = load_pack(name, &info, &|_| {}).await.map_err(|e| failed(e.status))?;
    let files = unpack(&all, &|_| {}).await.map_err(|e| failed(e.status))?;
    mount_optional_files(&fs, name, &files, info.version()).map_err(|e| js::said(&e))?;
    Ok(files.len())
}

impl PackSource for Packs {
    fn mounted(&self, kind: OptionalPack) -> bool {
        self.0.exists(&optional_pack_marker(&name_of(&kind)))
    }

    fn load(&self, kind: OptionalPack, done: Loaded) {
        let fs = self.0.clone();
        spawn_local(async move { done(mount(fs, kind).await) });
    }
}

/* ─── The link ───────────────────────────────────────────────────────────── */

fn random_bytes() -> [u8; 12] {
    let out = Uint8Array::new_with_length(12);
    let _ = call(&js::path(&["crypto"]), "getRandomValues", &[&out]);
    let mut bytes = [0; 12];
    out.copy_to(&mut bytes);
    bytes
}

struct Session {
    runtime: Rc<MpRuntime>,
    hub: Rc<HubClient>,
    detach: Vec<Box<dyn FnOnce()>>,
}

impl Session {
    fn stop(self) {
        for detach in self.detach {
            detach();
        }
        self.runtime.stop();
        self.hub.destroy();
    }
}

struct Wiring {
    me: Weak<Wiring>,
    host: Rc<MpHost>,
    mailbox: Mailbox,
    scheduler: Rc<dyn Scheduler>,
    seen: Rc<dyn Fn(Seen)>,
    session: RefCell<Option<Session>>,
    offs: RefCell<Vec<Cancel>>,
    /// The inviter whose changes the page hears.
    inviter: RefCell<Option<(Weak<Inviter>, Cancel)>>,
}

impl Wiring {
    fn listen(&self) {
        let mb = &self.mailbox;
        let mut offs = Vec::new();
        for t in ["mp_open", "mp_log", "ui_leave", "ui_invite", "ui_join_clipboard", "ui_copy_code"] {
            let seen = self.seen.clone();
            offs.push(BridgeLike::on(
                mb,
                t,
                Rc::new(move |msg: &L2J, _| match msg {
                    L2J::MpOpen { intent } => seen(Seen::Open(MpIntent::of(&name_of(intent)))),
                    L2J::MpLog { level, msg } => {
                        let loud = matches!(level, LogLevel::Error | LogLevel::Warn);
                        let line = ["[lua:", &name_of(level), "] ", msg].concat();
                        seen(Seen::Log { loud, line });
                    }
                    L2J::UiLeave {} => seen(Seen::Leave),
                    L2J::UiInvite {} => seen(Seen::Invite),
                    L2J::UiJoinClipboard {} => seen(Seen::JoinClipboard),
                    L2J::UiCopyCode {} => seen(Seen::CopyCode),
                    _ => {}
                }),
            ));
        }
        // What the page chrome shows, read off what the session tells Lua.
        for t in ["net_status", "lobby_view"] {
            let seen = self.seen.clone();
            offs.push(mb.on_send(
                t,
                Rc::new(move |msg: &J2L, _| match msg {
                    J2L::NetStatus { hub, .. } => seen(Seen::Hub(match hub {
                        bridge_protocol::HubState::Connected => HubState::Connected,
                        bridge_protocol::HubState::Connecting => HubState::Connecting,
                        bridge_protocol::HubState::Offline => HubState::Offline,
                    })),
                    J2L::LobbyView { state, is_host, .. } => {
                        seen(Seen::Lobby { code: state.code.clone(), is_host: *is_host });
                    }
                    _ => {}
                }),
            ));
        }
        let me = self.me.clone();
        offs.push(subscribe_active_inviter(Rc::new(move || {
            if let Some(me) = me.upgrade() {
                me.hear_inviter();
            }
        })));
        self.offs.borrow_mut().extend(offs);
    }

    fn hear_inviter(&self) {
        let active = active_inviter();
        let same = match (&*self.inviter.borrow(), &active) {
            (Some((held, _)), Some(active)) => held.upgrade().is_some_and(|h| Rc::ptr_eq(&h, active)),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        if let Some((_, off)) = self.inviter.take() {
            off();
        }
        if let Some(active) = active {
            let seen = self.seen.clone();
            let off = active.subscribe(Rc::new(move |state| {
                if let Some(code) = &state.code {
                    seen(Seen::Invited { code: code.clone(), sent: state.sent.clone() });
                }
            }));
            self.inviter.replace(Some((Rc::downgrade(&active), off)));
        }
    }

    fn session(&self, intent: StartIntent, invite: Option<String>) -> Option<Session> {
        let Some(hash) = content_hash() else {
            warn("[mp] this build names no multiplayer pack");
            return None;
        };
        let log: Rc<dyn Fn(&str, bool)> = Rc::new(|line, error| {
            // Routine lines stay quiet; a test build keeps them.
            if error || cfg!(feature = "mp-test") {
                warn(line);
            }
        });
        #[cfg(feature = "mp-test")]
        let (p2p, hash) = super::mp_test::overrides(hash);
        #[cfg(not(feature = "mp-test"))]
        let p2p = P2pTestHooks::default();
        let hub = HubClient::open();
        let fs = Rc::new(EngineFs(self.host.fs.clone()));
        let deps = RuntimeDeps {
            bridge: Rc::new(self.mailbox.clone()),
            hub: hub.clone(),
            connector: webrtc_connector(p2p),
            sched: self.scheduler.clone(),
            fs: Some(fs),
            kv: LocalStorage::open().map(|kv| Rc::new(kv) as Rc<dyn KeyValue>),
            snapshots: js::path(&["indexedDB"])
                .is_object()
                .then(|| Rc::new(Snapshots(Rc::default())) as Rc<dyn SnapshotStore>),
            content_hash: hash,
            test_build: cfg!(feature = "mp-test"),
            random_id: Rc::new(|| random_id(random_bytes())),
            random_seed: Rc::new(crypto_seed_string),
            random_int: Rc::new(|| i64::from(crypto_seed())),
            log: log.clone(),
            blocked_ids: Some(blocked_ids()),
            packs: Some(OptionalPacks::new(Rc::new(Packs(self.host.fs.clone())), log)),
        };
        let language = js::path(&["navigator", "language"]).as_string();
        let runtime = MpRuntime::new(deps, RuntimeOptions { intent, invite, language });
        #[allow(unused_mut)]
        let mut detach = attach(&runtime);
        #[cfg(feature = "mp-test")]
        detach.push(super::mp_test::install(&self.mailbox, &EngineFs(self.host.fs.clone()), &runtime));
        Some(Session { runtime, hub, detach })
    }
}

/// The queue's and the replays' extensions of the runtime; what undoes them.
fn attach(runtime: &Rc<MpRuntime>) -> Vec<Box<dyn FnOnce()>> {
    let queue = crate::mp::queue::attach::attach(runtime);
    let replay = crate::mp::replay::attach::attach(runtime, None);
    vec![Box::new(move || queue.detach()), Box::new(move || replay.detach())]
}

impl Link for Wiring {
    fn pack(&self, status: PackStatus) {
        let (status, progress, error) = match status {
            PackStatus::Loading(f) => (bridge_protocol::PackStatus::Loading, Some(f), None),
            PackStatus::Ready => (bridge_protocol::PackStatus::Ready, None, None),
            PackStatus::Error(e) => (bridge_protocol::PackStatus::Error, None, Some(e)),
        };
        self.mailbox.send(&J2L::MpPack { status, progress, error });
    }

    fn lobby_error(&self, code: &str) {
        self.mailbox.send(&J2L::LobbyError { code: code.to_owned() });
    }

    fn start(&self, intent: MpIntent, invite: Option<String>, done: Box<dyn FnOnce(bool)>) {
        let intent = match intent {
            MpIntent::Join => StartIntent::Join,
            MpIntent::Rejoin => StartIntent::Rejoin,
            MpIntent::Invite => StartIntent::Invite,
            MpIntent::Menu | MpIntent::Sp => StartIntent::Menu,
        };
        if self.session.borrow().is_none() {
            let session = self.session(intent, invite);
            self.session.replace(session);
        }
        done(self.session.borrow().is_some());
    }

    fn join(&self, code: &str) -> bool {
        let runtime = self.session.borrow().as_ref().map(|s| s.runtime.clone());
        runtime.inspect(|r| r.join(code)).is_some()
    }

    fn set_hidden(&self, hidden: bool) {
        let runtime = self.session.borrow().as_ref().map(|s| s.runtime.clone());
        if let Some(runtime) = runtime {
            runtime.set_hidden(hidden);
        }
    }

    fn invite(&self, code: &str, user_id: &str) {
        crate::mp::invites::invite_friend(code, user_id, Box::new(|_| {}));
    }

    fn stop(&self) {
        let session = self.session.take();
        if let Some(session) = session {
            session.stop();
        }
        for off in self.offs.take() {
            off();
        }
        if let Some((_, off)) = self.inviter.take() {
            off();
        }
        self.mailbox.stop();
    }
}

pub fn open(host: Rc<MpHost>, handover: Handover, seen: Rc<dyn Fn(Seen)>) -> Option<Rc<dyn Link>> {
    let scheduler = real_scheduler();
    let mut options = MailboxOptions::new(Rc::new(EngineFs(host.fs.clone())), scheduler.clone());
    options.hooks = Some(Rc::new(Tracking(host.clone())));
    options.last_lua_seq = handover.last_lua_seq.max(0.0) as u64;
    options.backlog = handover.backlog;
    options.on_log = Some(Box::new(|m| warn(&["[mp] ", m].concat())));
    options.on_drop = Some(Box::new(|d| {
        let mut line = ["[mp] dropped ", d.dir, " ", d.t.as_deref().unwrap_or_default(), ": ", d.error].concat();
        if let Some(detail) = &d.detail {
            line = [&line, " (", detail, ")"].concat();
        }
        warn(&line);
    }));
    let mailbox = Mailbox::new(options);
    let wiring = Rc::new_cyclic(|me| Wiring {
        me: me.clone(),
        host,
        mailbox,
        scheduler,
        seen,
        session: RefCell::default(),
        offs: RefCell::default(),
        inviter: RefCell::default(),
    });
    wiring.listen();
    Some(wiring)
}
